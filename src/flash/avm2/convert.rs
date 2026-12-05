use super::*;

impl Vm {
    pub fn to_primitive(&mut self, v: &Value, hint_string: bool) -> Result<Value> {
        let Value::Object(o) = v else {
            return Ok(v.clone());
        };
        if let Kind::Primitive(p) = &o.borrow().kind {
            return Ok(p.clone());
        }
        // Date objects default to the string hint; none are used by Iggy UIs.
        let order = if hint_string {
            ["toString", "valueOf"]
        } else {
            ["valueOf", "toString"]
        };
        for method in order {
            let f = self.get_property(v, &Name::public(method))?;
            if matches!(&f, Value::Object(f) if f.is_function()) {
                let r = self.call(&f, v.clone(), &[])?;
                if !matches!(r, Value::Object(_)) {
                    return Ok(r);
                }
            }
        }
        Err(self.type_error(1050, "Cannot convert object to primitive."))
    }

    pub fn to_number(&mut self, v: &Value) -> Result<f64> {
        match v {
            Value::Object(_) => Ok(self.to_primitive(v, false)?.primitive_to_number()),
            _ => Ok(v.primitive_to_number()),
        }
    }

    pub fn to_string(&mut self, v: &Value) -> Result<Rc<str>> {
        match v {
            Value::Object(_) => Ok(self.to_primitive(v, true)?.primitive_to_string()),
            _ => Ok(v.primitive_to_string()),
        }
    }

    pub fn to_int(&mut self, v: &Value) -> Result<i32> {
        Ok(value::to_int32(self.to_number(v)?))
    }

    pub fn to_uint(&mut self, v: &Value) -> Result<u32> {
        Ok(value::to_uint32(self.to_number(v)?))
    }

    /// `coerce_s`: null and undefined stay null.
    pub fn coerce_string(&mut self, v: &Value) -> Result<Value> {
        Ok(match v {
            Value::Undefined | Value::Null => Value::Null,
            Value::String(_) => v.clone(),
            _ => Value::String(self.to_string(v)?),
        })
    }

    pub fn class_of(&self, v: &Value) -> Option<Rc<Class>> {
        let b = self.b();
        match v {
            Value::Undefined | Value::Null => None,
            Value::Bool(_) => Some(b.boolean.clone()),
            Value::Number(_) if v.is_int() => Some(b.int.clone()),
            Value::Number(_) => Some(b.number.clone()),
            Value::String(_) => Some(b.string.clone()),
            Value::Object(o) => o.class(),
        }
    }

    /// AVM2 `istype`.
    pub fn is_type(&self, v: &Value, class: &Rc<Class>) -> bool {
        let b = self.b();
        if Rc::ptr_eq(class, &b.object) {
            return !v.is_nullish();
        }
        match v {
            Value::Undefined | Value::Null => false,
            Value::Number(_) if Rc::ptr_eq(class, &b.int) => v.is_int(),
            Value::Number(_) if Rc::ptr_eq(class, &b.uint) => v.is_uint(),
            Value::Number(_) => Rc::ptr_eq(class, &b.number),
            Value::Bool(_) => Rc::ptr_eq(class, &b.boolean),
            Value::String(_) => Rc::ptr_eq(class, &b.string),
            Value::Object(o) => {
                if let Kind::Primitive(p) = &o.borrow().kind {
                    if self.is_type(p, class) {
                        return true;
                    }
                }
                match o.class() {
                    Some(c) => c.is_subclass_of(class) || self.vector_matches(&c, class),
                    None => false,
                }
            }
        }
    }

    /// `Vector.<T>` instances are also `Vector.<*>`-typed objects only when
    /// the classes match exactly; the generic `Vector` base matches all.
    pub(super) fn vector_matches(&self, c: &Rc<Class>, class: &Rc<Class>) -> bool {
        c.applied.is_some() && Rc::ptr_eq(class, &self.b().vector)
    }

    /// AVM2 `coerce` to a class.
    pub fn coerce(&mut self, v: &Value, class: &Rc<Class>) -> Result<Value> {
        let b = self.b();
        if Rc::ptr_eq(class, &b.int) {
            return Ok(Value::from(self.to_int(v)?));
        }
        if Rc::ptr_eq(class, &b.uint) {
            return Ok(Value::from(self.to_uint(v)?));
        }
        if Rc::ptr_eq(class, &b.number) {
            return Ok(Value::from(self.to_number(v)?));
        }
        if Rc::ptr_eq(class, &b.boolean) {
            return Ok(Value::from(v.to_boolean()));
        }
        if Rc::ptr_eq(class, &b.string) {
            return self.coerce_string(v);
        }
        if Rc::ptr_eq(class, &b.object) {
            return Ok(if matches!(v, Value::Undefined) {
                Value::Null
            } else {
                v.clone()
            });
        }
        if v.is_nullish() {
            return Ok(Value::Null);
        }
        if self.is_type(v, class) {
            return Ok(v.clone());
        }
        let from = self
            .class_of(v)
            .map_or("?".to_string(), |c| c.name.qualified());
        Err(self.type_error(
            1034,
            format!(
                "Type Coercion failed: cannot convert {} to {}.",
                from,
                class.name.qualified()
            ),
        ))
    }

    /// Coerce a value stored into a typed slot.
    pub(super) fn coerce_slot(&mut self, slot: &object::Slot, v: Value) -> Result<Value> {
        let Some(unit) = &slot.unit else {
            return Ok(v);
        };
        if slot.type_name == 0 {
            return Ok(v);
        }
        if let Some(q) = unit.pools.qname(slot.type_name) {
            if q.ns.is_public() {
                match &*q.name {
                    "int" => return Ok(Value::from(self.to_int(&v)?)),
                    "uint" => return Ok(Value::from(self.to_uint(&v)?)),
                    "Number" => return Ok(Value::from(self.to_number(&v)?)),
                    "Boolean" => return Ok(Value::from(v.to_boolean())),
                    "String" => return self.coerce_string(&v),
                    "Object" => {
                        return Ok(if matches!(v, Value::Undefined) {
                            Value::Null
                        } else {
                            v
                        })
                    }
                    _ => {}
                }
            }
        }
        let unit = unit.clone();
        match self.resolve_type(&unit, slot.type_name)? {
            Some(class) => self.coerce(&v, &class),
            None => Ok(v),
        }
    }

    // ---- property access ----
}
