use super::*;

impl Vm {
    pub fn get_property(&mut self, target: &Value, name: &Name) -> Result<Value> {
        let Some((obj, traits, proto)) = self.lookup_target(target) else {
            return Err(self.null_error(target, name));
        };
        let local = name.local();
        if let Some(traits) = &traits {
            if let Some((q, binding)) = traits.find(local, &name.set) {
                let (q, binding) = (q.clone(), binding.clone());
                return self.read_binding(target, obj.as_ref(), &q, &binding, name);
            }
        }
        if let Some(o) = &obj {
            if let Some(v) = self.get_kind_property(o, name)? {
                return Ok(v);
            }
            if name.includes_public() {
                if let Some(v) = o.borrow().dynamic.get(&local) {
                    return Ok(v.clone());
                }
            }
        }
        if name.includes_public() {
            let mut p = proto;
            while let Some(o) = p {
                if let Some(v) = o.borrow().dynamic.get(&local) {
                    return Ok(v.clone());
                }
                p = o.borrow().proto.clone();
            }
        }
        // Sealed instances throw for unknown properties (#1069).
        let sealed = match target {
            Value::Object(o) => {
                o.class().is_some_and(|c| c.sealed)
                    && !matches!(o.borrow().kind, Kind::Class(_) | Kind::Function(_))
            }
            _ => true,
        };
        if sealed && !name.attribute {
            let class = self
                .class_of(target)
                .map_or("?".to_string(), |c| c.name.qualified());
            return Err(self.reference_error(
                1069,
                format!(
                    "Property {} not found on {} and there is no default value.",
                    local, class
                ),
            ));
        }
        Ok(Value::Undefined)
    }

    pub(super) fn read_binding(
        &mut self,
        target: &Value,
        obj: Option<&Obj>,
        q: &QName,
        binding: &Binding,
        name: &Name,
    ) -> Result<Value> {
        match binding {
            Binding::Slot(i) => Ok(match obj {
                Some(o) => o
                    .borrow()
                    .slots
                    .get(*i as usize)
                    .cloned()
                    .unwrap_or_default(),
                None => Value::Undefined,
            }),
            Binding::Method(m) => {
                if let Some(o) = obj {
                    if let Some(c) = o.borrow().closures.get(q) {
                        return Ok(Value::Object(c.clone()));
                    }
                }
                let scope = self.scope_for(m, target);
                let f = self.function(m.clone(), scope, Some(target.clone()));
                if let Some(o) = obj {
                    o.borrow_mut().closures.insert(q.clone(), f.clone());
                }
                Ok(Value::Object(f))
            }
            Binding::Accessor { get: Some(g), .. } => {
                let g = g.clone();
                let scope = self.scope_for(&g, target);
                self.call_method(&g, target.clone(), &[], scope, None)
            }
            Binding::Accessor { get: None, .. } => Err(self.reference_error(
                1077,
                format!("Illegal read of write-only property {}.", name.local()),
            )),
        }
    }

    /// The scope chain `method` runs in when called on `target`: its
    /// declaring class's scope, else the receiver's class scope.
    pub(super) fn get_kind_property(&mut self, o: &Obj, name: &Name) -> Result<Option<Value>> {
        let d = o.borrow();
        match &d.kind {
            Kind::Array(items) => {
                Ok(Self::index_of(name).map(|i| items.get(i).cloned().unwrap_or_default()))
            }
            Kind::Vector(v) => match Self::index_of(name) {
                Some(i) if i < v.items.len() => Ok(Some(v.items[i].clone())),
                Some(i) => {
                    let len = v.items.len();
                    drop(d);
                    Err(self.range_error(1125, format!("The index {i} is out of range {len}.")))
                }
                None => Ok(None),
            },
            Kind::Dictionary(entries) => {
                let key = name.name.clone().map(Value::String).unwrap_or_default();
                Ok(entries
                    .iter()
                    .find(|(k, _)| dictionary_key_eq(k, &key))
                    .map(|(_, v)| v.clone()))
            }
            Kind::Xml(_) | Kind::XmlList(_) => {
                drop(d);
                xml::get_property(self, o, name).map(Some)
            }
            _ => Ok(None),
        }
    }

    /// Dictionary access with an arbitrary key value (`d[obj]`).
    pub fn dictionary_get(&self, o: &Obj, key: &Value) -> Option<Value> {
        match &o.borrow().kind {
            Kind::Dictionary(entries) => Some(
                entries
                    .iter()
                    .find(|(k, _)| dictionary_key_eq(k, key))
                    .map(|(_, v)| v.clone())
                    .unwrap_or_default(),
            ),
            _ => None,
        }
    }

    pub fn set_property(&mut self, target: &Value, name: &Name, value: Value) -> Result<()> {
        self.write_property(target, name, value, false)
    }

    pub fn init_property(&mut self, target: &Value, name: &Name, value: Value) -> Result<()> {
        self.write_property(target, name, value, true)
    }

    pub(super) fn write_property(
        &mut self,
        target: &Value,
        name: &Name,
        value: Value,
        init: bool,
    ) -> Result<()> {
        let Value::Object(o) = target else {
            if target.is_nullish() {
                return Err(self.null_error(target, name));
            }
            // Writes to primitives are ignored for dynamic names, errors for fixed.
            return Ok(());
        };
        let local = name.local();
        let traits = o.borrow().traits.clone();
        if let Some(traits) = &traits {
            if let Some((_, binding)) = traits.find(local, &name.set) {
                match binding.clone() {
                    Binding::Slot(i) => {
                        let slot = traits.slots.get(i as usize).cloned().flatten();
                        if let Some(slot) = &slot {
                            if slot.constant && !init {
                                return Err(self.reference_error(
                                    1074,
                                    format!("Illegal write to read-only property {}.", local),
                                ));
                            }
                        }
                        let value = match &slot {
                            Some(s) => self.coerce_slot(s, value)?,
                            None => value,
                        };
                        let mut d = o.borrow_mut();
                        if d.slots.len() <= i as usize {
                            d.slots.resize(i as usize + 1, Value::Undefined);
                        }
                        d.slots[i as usize] = value;
                        return Ok(());
                    }
                    Binding::Accessor { set: Some(s), .. } => {
                        let scope = self.scope_for(&s, target);
                        self.call_method(&s, target.clone(), &[value], scope, None)?;
                        return Ok(());
                    }
                    Binding::Accessor { set: None, .. } => {
                        return Err(self.reference_error(
                            1074,
                            format!("Illegal write to read-only property {}.", local),
                        ));
                    }
                    Binding::Method(_) => {
                        return Err(self.reference_error(
                            1037,
                            format!("Cannot assign to a method {}.", local),
                        ));
                    }
                }
            }
        }
        {
            let mut d = o.borrow_mut();
            match &mut d.kind {
                Kind::Array(items) => {
                    if let Some(i) = Self::index_of(name) {
                        if items.len() <= i {
                            items.resize(i + 1, Value::Undefined);
                        }
                        items[i] = value;
                        return Ok(());
                    }
                }
                Kind::Dictionary(entries) => {
                    let key = Value::String(local.into());
                    dictionary_set(entries, key, value);
                    return Ok(());
                }
                _ => {}
            }
        }
        let vector = matches!(o.borrow().kind, Kind::Vector(_));
        if vector {
            if let Some(i) = Self::index_of(name) {
                return builtins::vector_set(self, o, i, value);
            }
        }
        if matches!(o.borrow().kind, Kind::Xml(_) | Kind::XmlList(_)) {
            return xml::set_property(self, o, name, value);
        }
        let dynamic = o.class().is_none_or(|c| !c.sealed)
            || matches!(o.borrow().kind, Kind::Class(_) | Kind::Function(_));
        if !dynamic || !name.includes_public() {
            let class = o.class().map_or("?".to_string(), |c| c.name.qualified());
            return Err(self.reference_error(
                1056,
                format!("Cannot create property {} on {}.", local, class),
            ));
        }
        o.borrow_mut().dynamic.set(local.into(), value);
        Ok(())
    }

    pub fn set_dictionary(&mut self, o: &Obj, key: Value, value: Value) -> bool {
        match &mut o.borrow_mut().kind {
            Kind::Dictionary(entries) => {
                dictionary_set(entries, key, value);
                true
            }
            _ => false,
        }
    }

    pub fn delete_property(&mut self, target: &Value, name: &Name) -> Result<bool> {
        let Value::Object(o) = target else {
            return Ok(true);
        };
        let local = name.local();
        if let Some(traits) = o.borrow().traits.clone() {
            if traits.find(local, &name.set).is_some() {
                return Ok(false);
            }
        }
        let mut d = o.borrow_mut();
        match &mut d.kind {
            Kind::Array(items) => {
                if let Some(i) = Self::index_of(name) {
                    if i < items.len() {
                        items[i] = Value::Undefined;
                    }
                    return Ok(true);
                }
            }
            Kind::Dictionary(entries) => {
                let key = Value::String(local.into());
                entries.retain(|(k, _)| !dictionary_key_eq(k, &key));
                return Ok(true);
            }
            _ => {}
        }
        if name.includes_public() {
            d.dynamic.delete(&local);
        }
        Ok(true)
    }

    pub fn delete_dictionary(&mut self, o: &Obj, key: &Value) -> bool {
        match &mut o.borrow_mut().kind {
            Kind::Dictionary(entries) => {
                entries.retain(|(k, _)| !dictionary_key_eq(k, key));
                true
            }
            _ => false,
        }
    }

    /// The `in` operator and `hasproperty`.
    pub fn has_property(&mut self, target: &Value, name: &Name) -> Result<bool> {
        let Some((obj, traits, proto)) = self.lookup_target(target) else {
            return Err(self.null_error(target, name));
        };
        let local = name.local();
        if traits
            .as_ref()
            .is_some_and(|t| t.find(local, &name.set).is_some())
        {
            return Ok(true);
        }
        if let Some(o) = &obj {
            let d = o.borrow();
            match &d.kind {
                Kind::Array(items) => {
                    if let Some(i) = Self::index_of(name) {
                        return Ok(i < items.len());
                    }
                }
                Kind::Vector(v) => {
                    if let Some(i) = Self::index_of(name) {
                        return Ok(i < v.items.len());
                    }
                }
                Kind::Dictionary(entries) => {
                    let key = Value::String(local.into());
                    return Ok(entries.iter().any(|(k, _)| dictionary_key_eq(k, &key)));
                }
                _ => {}
            }
            if name.includes_public() && d.dynamic.contains(&local) {
                return Ok(true);
            }
        }
        if name.includes_public() {
            let mut p = proto;
            while let Some(o) = p {
                if o.borrow().dynamic.contains(&local) {
                    return Ok(true);
                }
                p = o.borrow().proto.clone();
            }
        }
        Ok(false)
    }

    /// Whether `target` has `name` as a fixed or own property (scope search).
    pub(super) fn has_own_or_trait(&self, target: &Value, name: &Name) -> bool {
        let Value::Object(o) = target else {
            return false;
        };
        let d = o.borrow();
        let local = name.name.as_deref().unwrap_or("*");
        if d.traits
            .as_ref()
            .is_some_and(|t| t.find(local, &name.set).is_some())
        {
            return true;
        }
        name.includes_public() && d.dynamic.contains(local)
    }

    /// `findproperty` / `findpropstrict` over a scope stack.
    pub fn find_property(&mut self, scopes: &[Scope], name: &Name, strict: bool) -> Result<Value> {
        for scope in scopes.iter().rev() {
            if scope.with {
                if self.has_property(&scope.value, name)? {
                    return Ok(scope.value.clone());
                }
            } else if self.has_own_or_trait(&scope.value, name) {
                return Ok(scope.value.clone());
            }
        }
        if let Some(g) = self.find_definition(name)? {
            return Ok(g);
        }
        if strict {
            return Err(
                self.reference_error(1065, format!("Variable {} is not defined.", name.local()))
            );
        }
        Ok(scopes.first().map(|s| s.value.clone()).unwrap_or_default())
    }

    pub fn call_property(&mut self, target: &Value, name: &Name, args: &[Value]) -> Result<Value> {
        if let Some((_, Some(traits), _)) = self.lookup_target(target) {
            let local = name.local();
            if let Some((_, Binding::Method(m))) = traits.find(local, &name.set) {
                let scope = self.scope_for(m, target);
                return self.call_method(m, target.clone(), args, scope, None);
            }
        }
        let f = self.get_property(target, name)?;
        match &f {
            Value::Object(fo) if fo.is_function() || fo.as_class().is_some() => {
                // Calling a property passes the object as receiver, except
                // for primitive receivers of class calls (`String(x)`).
                self.call(&f, target.clone(), args)
            }
            _ => Err(self.type_error(1006, format!("{} is not a function.", name.local()))),
        }
    }
}
