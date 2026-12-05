use super::*;

impl Vm {
    pub fn call(&mut self, f: &Value, this: Value, args: &[Value]) -> Result<Value> {
        let Value::Object(o) = f else {
            return Err(self.type_error(1006, "value is not a function."));
        };
        let kind = {
            let d = o.borrow();
            match &d.kind {
                Kind::Function(func) => Some(func.clone()),
                _ => None,
            }
        };
        if let Some(func) = kind {
            let this = func.this.clone().unwrap_or(this);
            // Unbound functions called with null receive the global object.
            return self.call_method(
                &func.method,
                this,
                args,
                func.scope.clone(),
                Some(o.clone()),
            );
        }
        if let Some(class) = o.as_class() {
            return self.call_class(&class, args);
        }
        Err(self.type_error(1006, "value is not a function."))
    }

    /// Calling a class: conversion for builtins, cast for other classes.
    pub(super) fn call_class(&mut self, class: &Rc<Class>, args: &[Value]) -> Result<Value> {
        if let Some(call) = class.native.and_then(|n| n.call) {
            return call(self, &Value::Object(class.object()), args);
        }
        let v = args.first().cloned().unwrap_or_default();
        if v.is_nullish() {
            return Ok(Value::Null);
        }
        if self.is_type(&v, class) {
            return Ok(v);
        }
        self.coerce(&v, class)
    }

    pub fn construct(&mut self, ctor: &Value, args: &[Value]) -> Result<Value> {
        let Value::Object(o) = ctor else {
            return Err(self.type_error(1007, "Instantiation attempted on a non-constructor."));
        };
        if let Some(class) = o.as_class() {
            return self.construct_class(&class, args);
        }
        if o.is_function() {
            // A plain function used as a constructor.
            let proto = match self.get_property(ctor, &Name::public("prototype"))? {
                Value::Object(p) => Some(p),
                _ => Some(self.b().object.prototype()),
            };
            let class = self.b().object.clone();
            let object = self.new_object(ObjectData {
                traits: Some(class.instance.clone()),
                class: Some(class),
                ..ObjectData::plain(proto)
            });
            let r = self.call(ctor, Value::Object(object.clone()), args)?;
            return Ok(match r {
                Value::Object(_) => r,
                _ => Value::Object(object),
            });
        }
        Err(self.type_error(1007, "Instantiation attempted on a non-constructor."))
    }

    pub fn construct_class(&mut self, class: &Rc<Class>, args: &[Value]) -> Result<Value> {
        let this = Value::Object(self.allocate(class)?);
        self.run_constructor(class, &this, args)?;
        Ok(this)
    }

    /// Allocate an instance without running its constructor (Iggy allocates
    /// timeline objects first and constructs them later, `FUN_1410452c0`).
    pub fn allocate(&mut self, class: &Rc<Class>) -> Result<Obj> {
        if class.interface {
            return Err(
                self.type_error(1001, format!("{} is an interface.", class.name.qualified()))
            );
        }
        let kind = match class.allocator() {
            Some((_, alloc)) => alloc(self, class)?,
            None => Kind::Plain,
        };
        Ok(self.new_object(ObjectData {
            class: Some(class.clone()),
            traits: Some(class.instance.clone()),
            proto: Some(class.prototype()),
            slots: class.instance.initial_slots(),
            dynamic: Default::default(),
            closures: HashMap::new(),
            kind,
            weak_dictionary_keys: false,
        }))
    }

    /// Run `class`'s instance initializer on `this` (`construct`/`constructsuper`).
    pub fn run_constructor(
        &mut self,
        class: &Rc<Class>,
        this: &Value,
        args: &[Value],
    ) -> Result<()> {
        if let Some(init) = &class.instance_init {
            let scope = class.scope.borrow().clone();
            self.call_method(init, this.clone(), args, scope, None)?;
            return Ok(());
        }
        if let Some(init) = class.native.and_then(|n| n.init) {
            init(self, this, args)?;
            return Ok(());
        }
        match &class.super_class {
            Some(s) => self.run_constructor(&s.clone(), this, args),
            None => Ok(()),
        }
    }

    /// Execute a method with a receiver, arguments and captured scope.
    pub fn call_method(
        &mut self,
        method: &Rc<Method>,
        this: Value,
        args: &[Value],
        scope: Rc<[Scope]>,
        callee: Option<Obj>,
    ) -> Result<Value> {
        if self.depth >= MAX_CALL_DEPTH {
            return Err(Error::Internal(
                "Error #1023: Stack overflow occurred.".into(),
            ));
        }
        self.depth += 1;
        self.stack.push(match &method.kind {
            MethodKind::Bytecode { unit, index } => unit.method_label(*index),
            _ => method.name.clone(),
        });
        let result = match &method.kind {
            MethodKind::Native(f) => f(self, &this, args),
            MethodKind::Unimplemented(address) => Err(Error::Internal(format!(
                "Iggy native {} ({address:#x}) is not ported",
                method.name
            ))),
            MethodKind::Field { offset, ty, set } => {
                self.native_field(&this, *offset, ty, *set, args)
            }
            MethodKind::Bytecode { unit, index } => {
                let (unit, index) = (unit.clone(), *index);
                interpreter::run(self, &unit, index, this, args, scope, callee)
            }
        };
        self.depth -= 1;
        if result.is_err() && self.failure_stack.is_none() {
            self.failure_stack = Some(self.stack.clone());
        }
        self.stack.pop();
        result
    }

    /// A native field shared accessor. Number fields are stored as f32 (the
    /// accessors read and write 32-bit floats), Boolean fields as bytes.
    pub(super) fn native_field(
        &mut self,
        this: &Value,
        offset: u32,
        ty: &str,
        set: bool,
        args: &[Value],
    ) -> Result<Value> {
        let Some(o) = this.as_object() else {
            return Err(self.type_error(1009, "null receiver"));
        };
        // TextField bytes live in the text object.
        if let Some(mut t) = crate::flash::text::text_object(o) {
            if let Some(v) = t.flag(offset) {
                if set {
                    t.set_flag(offset, args.first().is_some_and(Value::to_boolean));
                    return Ok(Value::Undefined);
                }
                return Ok(Value::Bool(v));
            }
        }
        if set {
            let v = args.first().cloned().unwrap_or_default();
            let v = match ty {
                "Boolean" => Value::Bool(v.to_boolean()),
                "Number" => Value::Number(self.to_number(&v)? as f32 as f64),
                "int" => Value::from(self.to_int(&v)?),
                "uint" => Value::from(self.to_uint(&v)?),
                _ => v,
            };
            if let Some(mut n) = o.host_mut::<crate::flash::Native>() {
                n.fields.insert(offset, v);
            }
            return Ok(Value::Undefined);
        }
        let stored = o
            .host::<crate::flash::Native>()
            .and_then(|n| n.fields.get(&offset).cloned());
        Ok(stored.unwrap_or(match ty {
            "Boolean" => Value::Bool(false),
            "Number" | "int" | "uint" => Value::Number(0.0),
            _ => Value::Undefined,
        }))
    }
}
