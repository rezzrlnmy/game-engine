pub mod character_motor3d;
pub mod collision;
pub mod collision3d;
pub mod rigidbody3d;
pub mod shapes;
pub mod shapes3d;
pub mod water3d;

pub use character_motor3d::{
    CharacterMotor3D, CharacterMoveState, FallTier, LandingEvent, MotorConfig, MotorInput,
};
pub use collision::{check_collision, CollisionInfo};
pub use collision3d::{check_collision_3d, raycast_colliders_3d, CollisionInfo3D};
pub use rigidbody3d::{step_rigid_bodies_3d, RigidBody3D};
pub use shapes::Shape2D;
pub use shapes3d::{Aabb3D, Ray3D, Shape3D};
pub use water3d::{BuoyancyResult, WaterRipple, WaterVolume3D};
