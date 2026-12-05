//! An AVM2 (ActionScript 3) virtual machine for Iggy movies.
//!
//! Opcode and conversion semantics follow the AVM2 Overview and ECMA-262
//! rules that Iggy's verifier and interpreter implement; Iggy-specific
//! behavior is cited where the executable defines it.
pub mod builtins;
mod call;
mod convert;
mod heap;
mod interpreter;
pub mod name;
pub mod native_class;
pub mod object;
mod property;
pub mod unit;
pub mod value;
pub mod xml;

use std::{cell::Cell, rc::Rc};

use hashbrown::HashMap;
pub use interpreter::{loose_equals, strict_equals};
use name::{Name, Namespace, PoolName, QName};
use object::{Binding, Class, Function, Kind, Method, MethodKind, Obj, ObjectData, Scope, Traits};
use unit::Unit;
use value::Value;

/// Script and native failures. Thrown AS3 values propagate as `Throw`.
#[derive(Clone, Debug)]
pub enum Error {
    Throw(Value),
    Internal(String),
}

impl From<String> for Error {
    fn from(s: String) -> Self {
        Error::Internal(s)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Iggy's verifier limits (`Verification error: ...` strings near the
/// interpreter); the rewrite enforces the call depth used by Flash players.
const MAX_CALL_DEPTH: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ScriptState {
    Pending,
    Running,
    Done,
}

pub struct Script {
    unit: Rc<Unit>,
    index: usize,
    global: Obj,
    state: Cell<ScriptState>,
}

/// Core classes the interpreter needs directly.
pub struct Builtins {
    pub object: Rc<Class>,
    pub function: Rc<Class>,
    pub class: Rc<Class>,
    pub array: Rc<Class>,
    pub string: Rc<Class>,
    pub number: Rc<Class>,
    pub int: Rc<Class>,
    pub uint: Rc<Class>,
    pub boolean: Rc<Class>,
    pub namespace: Rc<Class>,
    pub vector: Rc<Class>,
    pub xml: Rc<Class>,
    pub xml_list: Rc<Class>,
    pub error: Rc<Class>,
    pub type_error: Rc<Class>,
    pub reference_error: Rc<Class>,
    pub range_error: Rc<Class>,
    pub argument_error: Rc<Class>,
}

pub struct Vm {
    heap: Rc<heap::Heap>,
    pub units: Vec<Rc<Unit>>,
    scripts: Vec<Rc<Script>>,
    /// Script-defined names in load order of their defining scripts.
    definitions: HashMap<QName, Rc<Script>>,
    /// Natively provided definitions (top-level builtins and `flash.*`).
    pub natives: HashMap<QName, Value>,
    pub builtins: Option<Builtins>,
    /// Applied `Vector.<T>` classes by element type address (0 = `*`).
    vectors: HashMap<usize, Rc<Class>>,
    depth: usize,
    /// `trace` output.
    pub trace: Vec<String>,
    /// Host state for native classes.
    pub host: Box<dyn std::any::Any>,
    pub started: std::time::Instant,
    /// Labels of executing methods, and the stack captured at the first
    /// failure since the last `take_failure_stack`.
    stack: Vec<Rc<str>>,
    pub failure_stack: Option<Vec<Rc<str>>>,
    /// Native classes built from the Iggy table, by simple name.
    pub table_classes: HashMap<&'static str, Rc<Class>>,
    /// Differences between the Rust natives and Iggy's table.
    pub native_report: Vec<String>,
    /// The `findpropstrict` holder of `natives`, rebuilt when they change.
    pub native_holder: Option<Obj>,
    pub random: u64,
}

impl Vm {
    pub fn new() -> Self {
        let mut vm = Vm {
            heap: Rc::default(),
            units: Vec::new(),
            scripts: Vec::new(),
            definitions: HashMap::new(),
            natives: HashMap::new(),
            builtins: None,
            vectors: HashMap::new(),
            depth: 0,
            trace: Vec::new(),
            host: Box::new(()),
            started: std::time::Instant::now(),
            stack: Vec::new(),
            failure_stack: None,
            table_classes: HashMap::new(),
            native_report: Vec::new(),
            native_holder: None,
            random: 0x9e37_79b9_7f4a_7c15,
        };
        builtins::install(&mut vm);
        vm
    }

    pub fn b(&self) -> &Builtins {
        self.builtins.as_ref().expect("builtins installed")
    }

    pub(crate) fn new_object(&self, data: ObjectData) -> Obj {
        self.heap.allocate(data)
    }

    pub fn collect_garbage(&self) {
        self.heap.collect(true);
    }

    pub(crate) fn collect_at_safepoint(&self) {
        self.heap.collect(false);
    }

    // ---- errors ----

    pub(super) fn error_of(&mut self, class: Rc<Class>, id: u32, message: String) -> Error {
        let text = format!("Error #{id}: {message}");
        match self.construct_class(&class, &[Value::from(text.clone()), Value::from(id)]) {
            Ok(v) => Error::Throw(v),
            Err(_) => Error::Internal(text),
        }
    }

    pub fn type_error(&mut self, id: u32, message: impl Into<String>) -> Error {
        let class = self.b().type_error.clone();
        self.error_of(class, id, message.into())
    }

    pub fn reference_error(&mut self, id: u32, message: impl Into<String>) -> Error {
        let class = self.b().reference_error.clone();
        self.error_of(class, id, message.into())
    }

    pub fn range_error(&mut self, id: u32, message: impl Into<String>) -> Error {
        let class = self.b().range_error.clone();
        self.error_of(class, id, message.into())
    }

    /// `LAB_1410b38e0`: unimplemented natives throw IllegalOperationError.
    pub fn illegal_operation(&mut self) -> Error {
        match self.table_classes.get("IllegalOperationError").cloned() {
            Some(class) => self.error_of(class, 0, String::new()),
            None => Error::Internal("IllegalOperationError".into()),
        }
    }

    /// `FUN_1410459a0(player, code)`: an Iggy native error; `FUN_14100b120`
    /// maps codes 0x71..0x79 to Error, ArgumentError, DefinitionError,
    /// IllegalOperationError, RangeError, ReferenceError, StackOverflowError,
    /// TypeError and VerifyError. The message atom is not modelled.
    pub fn iggy_error(&mut self, code: u32) -> Error {
        const CLASSES: [&str; 9] = [
            "Error",
            "ArgumentError",
            "DefinitionError",
            "IllegalOperationError",
            "RangeError",
            "ReferenceError",
            "StackOverflowError",
            "TypeError",
            "VerifyError",
        ];
        let name = CLASSES
            .get(code.wrapping_sub(0x71) as usize)
            .copied()
            .unwrap_or("Error");
        let class = self.table_classes.get(name).cloned().or_else(|| {
            self.class_by_name(name)
                .ok()
                .flatten()
                .and_then(|v| v.as_object().and_then(Obj::as_class))
        });
        match class {
            Some(class) => self.error_of(class, 0, String::new()),
            None => Error::Internal(name.into()),
        }
    }

    pub fn argument_error(&mut self, id: u32, message: impl Into<String>) -> Error {
        let class = self.b().argument_error.clone();
        self.error_of(class, id, message.into())
    }

    // ---- loading ----

    /// Load an ABC block. Script traits become definitions; scripts run on
    /// first reference, and the last script is the entry point.
    pub fn load_abc(&mut self, abc: &[u8]) -> Result<Rc<Unit>> {
        let parsed = swf::avm2::read::Reader::new(abc)
            .read()
            .map_err(|e| Error::Internal(format!("ABC: {e}")))?;
        self.load_shared_abc(Rc::new(parsed))
    }

    pub fn load_shared_abc(&mut self, parsed: Rc<swf::avm2::types::AbcFile>) -> Result<Rc<Unit>> {
        let unit = Unit::with_shared_abc(
            self.units.len() as u32,
            parsed,
            Some(self.b().namespace.clone()),
        );
        unit.set_heap(Rc::downgrade(&self.heap));
        self.units.push(unit.clone());
        for (index, script) in unit.abc.scripts.iter().enumerate() {
            let traits = unit::build_traits(&unit, &script.traits, None)?;
            let traits = Rc::new(traits);
            let global = self.new_object(ObjectData {
                slots: traits.initial_slots(),
                traits: Some(traits.clone()),
                proto: Some(self.b().object.prototype()),
                ..ObjectData::plain(None)
            });
            let script_ref = Rc::new(Script {
                unit: unit.clone(),
                index,
                global,
                state: Cell::new(ScriptState::Pending),
            });
            for name in traits.bindings.keys() {
                self.definitions
                    .entry(name.clone())
                    .or_insert_with(|| script_ref.clone());
            }
            self.scripts.push(script_ref);
        }
        Ok(unit)
    }

    pub(super) fn ensure_script(&mut self, script: &Rc<Script>) -> Result<()> {
        if script.state.get() != ScriptState::Pending {
            return Ok(());
        }
        script.state.set(ScriptState::Running);
        let scope: Rc<[Scope]> = Rc::new([Scope {
            value: Value::Object(script.global.clone()),
            with: false,
        }]);
        let functions =
            unit::function_traits(&script.unit, &script.unit.abc.scripts[script.index].traits);
        for (name, method) in functions {
            let f = self.function(script.unit.method(method), scope.clone(), None);
            self.init_property(
                &Value::Object(script.global.clone()),
                &Name::qname(&name),
                f.into(),
            )?;
        }
        let init = script.unit.abc.scripts[script.index].init_method.0;
        let method = script.unit.method(init);
        let result = self.call_method(
            &method,
            Value::Object(script.global.clone()),
            &[],
            Rc::new([]),
            None,
        );
        script.state.set(ScriptState::Done);
        result.map(|_| ())
    }

    /// Run every loaded script that has not run (Iggy runs a movie's
    /// entry script when the player is created).
    pub fn run_entry_script(&mut self, unit: &Rc<Unit>) -> Result<()> {
        let last = self
            .scripts
            .iter()
            .filter(|s| Rc::ptr_eq(&s.unit, unit))
            .last()
            .cloned();
        match last {
            Some(script) => self.ensure_script(&script),
            None => Ok(()),
        }
    }

    /// Resolve a global definition (class, function, namespace, variable).
    pub fn get_definition(&mut self, q: &QName) -> Result<Option<Value>> {
        if let Some(v) = self.natives.get(q) {
            return Ok(Some(v.clone()));
        }
        let Some(script) = self.definitions.get(q).cloned() else {
            return Ok(None);
        };
        self.ensure_script(&script)?;
        self.get_property(&Value::Object(script.global.clone()), &Name::qname(q))
            .map(Some)
    }

    /// The global object (script or native holder) that defines `name`.
    pub(super) fn find_definition(&mut self, name: &Name) -> Result<Option<Value>> {
        let Some(local) = &name.name else {
            return Ok(None);
        };
        for ns in name.set.iter() {
            let q = QName {
                ns: ns.clone(),
                name: local.clone(),
            };
            if self.natives.contains_key(&q) {
                return Ok(Some(Value::Object(self.native_holder(&q))));
            }
            if let Some(script) = self.definitions.get(&q).cloned() {
                self.ensure_script(&script)?;
                return Ok(Some(Value::Object(script.global.clone())));
            }
        }
        Ok(None)
    }

    /// Natives live in a single holder object exposing them as properties.
    pub(super) fn native_holder(&mut self, _q: &QName) -> Obj {
        builtins::native_globals(self)
    }

    /// The class for a type multiname, if defined (used for coercion).
    pub fn resolve_type(&mut self, unit: &Rc<Unit>, index: u32) -> Result<Option<Rc<Class>>> {
        match unit.pools.name(index) {
            PoolName::Any => Ok(None),
            PoolName::QName { name, .. } => Ok(self
                .get_definition(&name)?
                .and_then(|v| v.as_object().and_then(Obj::as_class))),
            PoolName::TypeName { base, params } => {
                let base = self.resolve_type(unit, base)?;
                let param = match params.first() {
                    Some(&p) => self.resolve_type(unit, p)?,
                    None => None,
                };
                match base {
                    Some(b) if Rc::ptr_eq(&b, &self.b().vector) => {
                        Ok(Some(self.vector_class(param)?))
                    }
                    _ => Ok(None),
                }
            }
            _ => Ok(None),
        }
    }

    // ---- object creation ----

    pub fn plain_object(&self) -> Obj {
        let object = self.b().object.clone();
        self.new_object(ObjectData {
            class: Some(object.clone()),
            traits: Some(object.instance.clone()),
            ..ObjectData::plain(Some(object.prototype()))
        })
    }

    pub fn array(&self, items: Vec<Value>) -> Obj {
        let array = self.b().array.clone();
        self.new_object(ObjectData {
            class: Some(array.clone()),
            traits: Some(array.instance.clone()),
            kind: Kind::Array(items),
            ..ObjectData::plain(Some(array.prototype()))
        })
    }

    pub fn function(&self, method: Rc<Method>, scope: Rc<[Scope]>, this: Option<Value>) -> Obj {
        let function = self.b().function.clone();
        let proto = self.plain_object();
        let f = self.new_object(ObjectData {
            class: Some(function.clone()),
            traits: Some(function.instance.clone()),
            kind: Kind::Function(Function {
                method,
                scope,
                this,
            }),
            ..ObjectData::plain(Some(function.prototype()))
        });
        // Every function closure gets a fresh prototype object.
        proto
            .borrow_mut()
            .dynamic
            .set("constructor".into(), Value::Object(f.clone()));
        proto
            .borrow_mut()
            .dynamic
            .set_enumerable("constructor", false);
        f.borrow_mut()
            .dynamic
            .set("prototype".into(), Value::Object(proto));
        f.borrow_mut().dynamic.set_enumerable("prototype", false);
        f
    }

    pub fn native_function(&self, name: &str, f: object::NativeFn) -> Obj {
        self.function(Method::native(name, f), Rc::new([]), None)
    }

    /// Create the class object and prototype for a newly defined class.
    pub fn finish_class(&mut self, class: &Rc<Class>, scope: Rc<[Scope]>) -> Obj {
        let class_class = self.builtins.as_ref().map(|b| b.class.clone());
        // Base-less classes (interfaces) still chain to Object.prototype.
        let object_proto = self.builtins.as_ref().map(|b| b.object.prototype());
        let proto_parent = class
            .super_class
            .as_ref()
            .map(|s| s.prototype())
            .or(object_proto);
        let prototype = self.new_object(ObjectData {
            class: self.builtins.as_ref().map(|b| b.object.clone()),
            ..ObjectData::plain(proto_parent)
        });
        let object = self.new_object(ObjectData {
            class: class_class.clone(),
            slots: class.statics.initial_slots(),
            traits: Some(class.statics.clone()),
            kind: Kind::Class(class.clone()),
            ..ObjectData::plain(class_class.as_ref().map(|c| c.prototype()))
        });
        prototype
            .borrow_mut()
            .dynamic
            .set("constructor".into(), Value::Object(object.clone()));
        prototype
            .borrow_mut()
            .dynamic
            .set_enumerable("constructor", false);
        *class.object.borrow_mut() = Some(object.clone());
        *class.prototype.borrow_mut() = Some(prototype);
        *class.scope.borrow_mut() = scope;
        object
    }

    /// `Vector.<element>`.
    pub fn vector_class(&mut self, element: Option<Rc<Class>>) -> Result<Rc<Class>> {
        let key = element.as_ref().map_or(0, |c| Rc::as_ptr(c) as usize);
        if let Some(c) = self.vectors.get(&key) {
            return Ok(c.clone());
        }
        let base = self.b().vector.clone();
        let name = format!(
            "Vector.<{}>",
            element.as_ref().map_or("*".into(), |e| e.name.qualified())
        );
        let class = Rc::new(Class {
            name: QName::new(Namespace::package("__AS3__.vec"), &name),
            super_class: base.super_class.clone(),
            interfaces: Vec::new(),
            instance: base.instance.clone(),
            statics: base.statics.clone(),
            instance_init: None,
            sealed: false,
            interface: false,
            native: base.native,
            object: Default::default(),
            prototype: Default::default(),
            scope: Default::default(),
            applied: Some(element),
        });
        self.finish_class(&class, Rc::new([]));
        *class.prototype.borrow_mut() = Some(base.prototype());
        self.vectors.insert(key, class.clone());
        Ok(class)
    }

    // ---- conversions ----

    pub(super) fn lookup_target(
        &self,
        v: &Value,
    ) -> Option<(Option<Obj>, Option<Rc<Traits>>, Option<Obj>)> {
        let b = self.b();
        let class = match v {
            Value::Undefined | Value::Null => return None,
            Value::Object(o) => {
                let d = o.borrow();
                return Some((Some(o.clone()), d.traits.clone(), d.proto.clone()));
            }
            Value::Bool(_) => &b.boolean,
            Value::Number(_) => &b.number,
            Value::String(_) => &b.string,
        };
        Some((None, Some(class.instance.clone()), Some(class.prototype())))
    }

    pub(super) fn null_error(&mut self, v: &Value, name: &Name) -> Error {
        if matches!(v, Value::Undefined) {
            self.type_error(
                1010,
                format!(
                    "A term is undefined and has no properties. ({})",
                    name.local()
                ),
            )
        } else {
            self.type_error(
                1009,
                format!(
                    "Cannot access a property or method of a null object reference. ({})",
                    name.local()
                ),
            )
        }
    }

    /// Array-style index for a public numeric name.
    pub(super) fn index_of(name: &Name) -> Option<usize> {
        let local = name.name.as_ref()?;
        if !name.includes_public() {
            return None;
        }
        let b = local.as_bytes();
        if b.is_empty() || (b.len() > 1 && b[0] == b'0') || !b.iter().all(u8::is_ascii_digit) {
            return None;
        }
        local
            .parse::<u32>()
            .ok()
            .filter(|&i| i != u32::MAX)
            .map(|i| i as usize)
    }

    pub(super) fn scope_for(&self, method: &Method, target: &Value) -> Rc<[Scope]> {
        if let Some(owner) = method.owner.borrow().as_ref().and_then(|w| w.upgrade()) {
            return owner.scope.borrow().clone();
        }
        self.method_scope(target)
    }

    /// The scope chain of `target`'s class.
    pub(super) fn method_scope(&self, target: &Value) -> Rc<[Scope]> {
        match target {
            Value::Object(o) => {
                let d = o.borrow();
                match &d.kind {
                    Kind::Class(c) => c.scope.borrow().clone(),
                    _ => d
                        .class
                        .as_ref()
                        .map(|c| c.scope.borrow().clone())
                        .unwrap_or_else(|| Rc::new([])),
                }
            }
            _ => Rc::new([]),
        }
    }

    /// Scope for a method declared by `class` (methods close over their
    /// declaring class's scope plus the class object).
    pub fn class_method_scope(&self, class: &Rc<Class>) -> Rc<[Scope]> {
        class.scope.borrow().clone()
    }

    pub fn class_by_name(&mut self, qualified: &str) -> Result<Option<Value>> {
        let (ns, name) = match qualified
            .rsplit_once("::")
            .or_else(|| qualified.rsplit_once('.'))
        {
            Some((ns, name)) => (ns, name),
            None => ("", qualified),
        };
        self.get_definition(&QName::new(Namespace::package(ns), name))
    }

    /// Create a class from an ABC class definition (`newclass`).
    pub fn new_class(
        &mut self,
        unit: &Rc<Unit>,
        index: u32,
        base: Value,
        scope: Rc<[Scope]>,
    ) -> Result<Obj> {
        let instance = &unit.abc.instances[index as usize];
        let name = unit
            .pools
            .qname(instance.name.0)
            .ok_or_else(|| Error::Internal("class name".into()))?;
        let super_class = match &base {
            Value::Object(o) => Some(
                o.as_class()
                    .ok_or_else(|| Error::Internal("base is not a class".into()))?,
            ),
            _ => None,
        };
        let mut interfaces = Vec::new();
        for i in &instance.interfaces {
            let iface = match unit.pools.name(i.0) {
                PoolName::Multiname { name, set, .. } => {
                    let n = Name {
                        name: Some(name),
                        set,
                        attribute: false,
                    };
                    let holder = self.find_property(&scope, &n, true)?;
                    self.get_property(&holder, &n)?
                }
                PoolName::QName { name, .. } => self.get_definition(&name)?.unwrap_or_default(),
                _ => Value::Undefined,
            };
            if let Some(c) = iface.as_object().and_then(Obj::as_class) {
                interfaces.push(c);
            }
        }
        let mut traits = unit::build_traits(
            unit,
            &instance.traits,
            super_class.as_ref().map(|s| &*s.instance),
        )?;
        // Interface method names alias the public implementation (Tamarin
        // binds interface namespaces to the class's public methods). The
        // interfaces of base classes are re-bound too, so an override of a
        // public method also answers its interface name.
        let mut all = Vec::new();
        fn collect(c: &Rc<Class>, out: &mut Vec<Rc<Class>>) {
            out.push(c.clone());
            for i in &c.interfaces {
                collect(i, out);
            }
        }
        for i in &interfaces {
            collect(i, &mut all);
        }
        let mut base = super_class.clone();
        while let Some(b) = base {
            for i in &b.interfaces {
                collect(i, &mut all);
            }
            base = b.super_class.clone();
        }
        for iface in &all {
            for q in iface.instance.bindings.keys() {
                let public = QName {
                    ns: Namespace::public(),
                    name: q.name.clone(),
                };
                if let Some(b) = traits.bindings.get(&public).cloned() {
                    traits.bindings.insert(q.clone(), b);
                }
            }
        }
        let class_def = &unit.abc.classes[index as usize];
        // Class objects are Class instances: statics extend its traits.
        let class_traits = self.b().class.instance.clone();
        let statics = unit::build_traits(unit, &class_def.traits, Some(&class_traits))?;
        let class = Rc::new(Class {
            name,
            super_class: super_class.clone(),
            interfaces,
            instance: Rc::new(traits),
            statics: Rc::new(statics),
            instance_init: Some(unit.method(instance.init_method.0)),
            sealed: instance.is_sealed,
            interface: instance.is_interface,
            native: None,
            object: Default::default(),
            prototype: Default::default(),
            scope: Default::default(),
            applied: None,
        });
        // Methods close over the defining scope plus the class object.
        let object = self.finish_class(&class, Rc::new([]));
        let mut chain: Vec<Scope> = scope.to_vec();
        chain.push(Scope {
            value: Value::Object(object.clone()),
            with: false,
        });
        let chain: Rc<[Scope]> = chain.into();
        *class.scope.borrow_mut() = chain.clone();
        unit.classes.borrow_mut()[index as usize] = Some(class.clone());
        // Record the declaring class of every method this class defines.
        let own = |t: &swf::avm2::types::Trait| match &t.kind {
            swf::avm2::types::TraitKind::Method { method, .. }
            | swf::avm2::types::TraitKind::Getter { method, .. }
            | swf::avm2::types::TraitKind::Setter { method, .. } => Some(method.0),
            _ => None,
        };
        let methods = instance
            .traits
            .iter()
            .chain(&class_def.traits)
            .filter_map(own)
            .chain([instance.init_method.0, class_def.init_method.0]);
        for m in methods {
            *unit.method(m).owner.borrow_mut() = Some(Rc::downgrade(&class));
        }
        for (q, method) in unit::function_traits(unit, &class_def.traits) {
            let f = self.function(unit.method(method), chain.clone(), None);
            self.init_property(&Value::Object(object.clone()), &Name::qname(&q), f.into())?;
        }
        let cinit = unit.method(class_def.init_method.0);
        self.call_method(&cinit, Value::Object(object.clone()), &[], chain, None)?;
        Ok(object)
    }
}

impl Default for Vm {
    fn default() -> Self {
        Self::new()
    }
}

/// Dictionary key identity: objects by reference, primitives by value
/// (with numeric strings and numbers kept distinct, as Flash does).
pub fn dictionary_key_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => x == y,
        (Value::String(x), Value::String(y)) => x == y,
        (Value::Number(x), Value::Number(y)) => x == y || (x.is_nan() && y.is_nan()),
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Null, Value::Null) | (Value::Undefined, Value::Undefined) => true,
        // A number key and its string spelling address the same slot.
        (Value::Number(n), Value::String(s)) | (Value::String(s), Value::Number(n)) => {
            *value::number_to_string(*n) == **s
        }
        _ => false,
    }
}

fn dictionary_set(entries: &mut Vec<(Value, Value)>, key: Value, value: Value) {
    match entries.iter_mut().find(|(k, _)| dictionary_key_eq(k, &key)) {
        Some(e) => e.1 = value,
        None => entries.push((key, value)),
    }
}

impl Drop for Vm {
    fn drop(&mut self) {
        for unit in &self.units {
            unit.release_runtime();
        }
        self.scripts.clear();
        self.definitions.clear();
        self.natives.clear();
        self.vectors.clear();
        self.native_holder = None;
        self.table_classes.clear();
        self.builtins = None;
        self.units.clear();
        self.host = Box::new(());
        self.heap.release();
    }
}
