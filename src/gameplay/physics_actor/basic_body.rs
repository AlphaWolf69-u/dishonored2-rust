//! Shared movement interface for embedded actors and trigger components.
//! Their actual vtables use the same five methods. This is not a fallback for
//! rigid bodies or unrecognized component types.
use super::{ActorBody, ActorMotionBody, PhysicsActorLinks, ResolvedMotion};

pub enum BasicBody {
    Embedded,
    Trigger {
        body: usize,
    },
    /// Projectile+20 vtable141b9c910 has the same six source callbacks.
    Projectile {
        body: usize,
    },
}
impl BasicBody {
    fn selected<'a>(
        &self,
        actors: &'a PhysicsActorLinks,
        actor: usize,
    ) -> Result<&'a ActorBody, String> {
        let actor = actors
            .actors
            .get_at(actor)
            .ok_or("basic movement body actor is missing")?;
        let expected = match self {
            Self::Embedded => actor.default_body,
            Self::Trigger { body } | Self::Projectile { body } => *body,
        };
        if actor.current_body != expected {
            return Err("selected movement body does not match its admitted interface".into());
        }
        actors
            .bodies
            .get(actor.current_body)
            .ok_or_else(|| "basic movement body is missing".into())
    }

    /// Vtable +10: both admitted body types accept pose updates (11d080).
    pub fn accepts_pose(&self, actors: &PhysicsActorLinks, actor: usize) -> Result<bool, String> {
        self.selected(actors, actor)?;
        Ok(true)
    }

    /// Vtable +20: the shared 399620 callback returns zero without side effects.
    pub fn update_pose(&self, actors: &PhysicsActorLinks, actor: usize) -> Result<bool, String> {
        self.selected(actors, actor)?;
        Ok(false)
    }

    /// Vtable +28: the same callback declines owning render-entity publication.
    pub fn handles_render_entity(
        &self,
        actors: &PhysicsActorLinks,
        actor: usize,
    ) -> Result<bool, String> {
        self.selected(actors, actor)?;
        Ok(false)
    }
}
impl ActorMotionBody for BasicBody {
    fn accepts(&mut self, actors: &mut PhysicsActorLinks, actor: usize) -> Result<bool, String> {
        self.selected(actors, actor)?;
        Ok(true)
    }
    fn apply(
        &mut self,
        actors: &mut PhysicsActorLinks,
        actor: usize,
        _motion: ResolvedMotion,
    ) -> Result<u8, String> {
        // +18 is 493270, not a physics velocity setter. In particular, the
        // constructor leaves this embedded body's reciprocal owner null.
        Ok(u8::from(self.selected(actors, actor)?.actor.is_some()))
    }
}

