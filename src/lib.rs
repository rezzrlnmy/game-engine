pub mod ai;
pub mod animation;
pub mod core;
pub mod input;
pub mod math;
pub mod nodes;
pub mod physics;
pub mod render;
pub mod scene;

pub mod prelude {
    pub use crate::ai::{
        AlertLevel, NpcActionState, NpcBrain, NpcDecision, NpcPerceptionConfig, NpcRole,
        SoundEvent, Team,
    };
    pub use crate::animation::{
        draw_skeleton_debug, humanoid_bones, Bone, BoneAttachment, BonePose, BoneTransform,
        HumanoidAnimParams, HumanoidAnimState, HumanoidAnimator, LimbMeshKind, Skeleton,
        UpperBodyAction,
    };
    pub use crate::core::{App, ConnectionId, EngineMode, SignalArg, SignalBus, Time};
    pub use crate::input::{InputEvent, InputMap, Key, MouseButton};
    pub use crate::math::{Mat4, Rect2, Transform2D, Transform3D, Vec2, Vec3, Vec4};
    pub use crate::nodes::{
        Area2D, Area3D, Camera2D, Camera3D, CharacterBody2D, CharacterBody3D, Collider3D,
        DirectionalLight3D, Label, MeshInstance3D, Node2D, Node3D, PointLight3D, Sprite2D, Timer,
        Water3D,
    };
    pub use crate::physics::{
        check_collision, check_collision_3d, raycast_colliders_3d, step_rigid_bodies_3d, Aabb3D,
        BuoyancyResult, CharacterMotor3D, CharacterMoveState, CollisionInfo, CollisionInfo3D,
        FallTier, LandingEvent, MotorConfig, MotorInput, Ray3D, RigidBody3D, Shape2D, Shape3D,
        WaterRipple, WaterVolume3D,
    };
    pub use crate::render::{
        save_as_ppm, CameraState3D, Canvas, Color, DirectionalLight, FogSettings, Material3D,
        Mesh3D, PointLight, Render3DState, ShadingMode, SkySettings, TerminalRenderer, Texture,
        Vertex3D, WindowManager,
    };
    pub use crate::scene::{
        Node, NodeContext, NodeEntry, NodeId, NodePath, NodeRegistry, PropType, PropValue,
        ReflectNode, SceneSerializer, SceneTree,
    };
}
