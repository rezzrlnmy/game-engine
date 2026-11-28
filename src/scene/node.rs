use crate::core::{SignalArg, SignalBus, Time};
use crate::input::{InputEvent, InputMap};
use crate::math::{Mat4, Vec2, Vec3};
use crate::render::Canvas;
use crate::scene::reflect::ReflectNode;
use crate::scene::tree::SceneTree;
use serde::{Deserialize, Serialize};
use std::any::Any;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub struct NodeId(pub u64);

pub struct NodeContext<'a> {
    pub current_id: NodeId,
    pub tree: &'a mut SceneTree,
    pub input: &'a InputMap,
    pub time: &'a Time,
    pub signals: &'a mut SignalBus,
}

impl<'a> NodeContext<'a> {
    #[inline]
    pub fn delta(&self) -> f32 {
        self.time.delta()
    }

    #[inline]
    pub fn physics_delta(&self) -> f32 {
        self.time.physics_delta()
    }

    #[inline]
    pub fn is_action_pressed(&self, action: &str) -> bool {
        self.input.is_action_pressed(action)
    }

    #[inline]
    pub fn is_action_just_pressed(&self, action: &str) -> bool {
        self.input.is_action_just_pressed(action)
    }

    #[inline]
    pub fn is_action_just_released(&self, action: &str) -> bool {
        self.input.is_action_just_released(action)
    }

    #[inline]
    pub fn get_vector(&self, neg_x: &str, pos_x: &str, neg_y: &str, pos_y: &str) -> Vec2 {
        self.input.get_vector(neg_x, pos_x, neg_y, pos_y)
    }

    #[inline]
    pub fn emit_signal(&mut self, name: &str, args: &[SignalArg]) {
        self.signals.emit(name, args);
    }

    #[inline]
    pub fn get_node(&self, path: &str) -> Option<NodeId> {
        self.tree.find_node(self.current_id, path)
    }

    #[inline]
    pub fn get_position(&self, id: NodeId) -> Vec2 {
        self.tree.get_position(id)
    }

    #[inline]
    pub fn set_position(&mut self, id: NodeId, pos: Vec2) {
        self.tree.set_position(id, pos);
    }

    #[inline]
    pub fn get_global_position(&self, id: NodeId) -> Vec2 {
        self.tree.get_global_position(id)
    }

    #[inline]
    pub fn my_position(&self) -> Vec2 {
        self.tree.get_position(self.current_id)
    }

    #[inline]
    pub fn set_my_position(&mut self, pos: Vec2) {
        self.tree.set_position(self.current_id, pos);
    }

    #[inline]
    pub fn my_global_position(&self) -> Vec2 {
        self.tree.get_global_position(self.current_id)
    }

    #[inline]
    pub fn get_position_3d(&self, id: NodeId) -> Vec3 {
        self.tree.get_position_3d(id)
    }

    #[inline]
    pub fn set_position_3d(&mut self, id: NodeId, pos: Vec3) {
        self.tree.set_position_3d(id, pos);
    }

    #[inline]
    pub fn get_rotation_3d(&self, id: NodeId) -> Vec3 {
        self.tree.get_rotation_3d(id)
    }

    #[inline]
    pub fn set_rotation_3d(&mut self, id: NodeId, rot_rad: Vec3) {
        self.tree.set_rotation_3d(id, rot_rad);
    }

    #[inline]
    pub fn get_scale_3d(&self, id: NodeId) -> Vec3 {
        self.tree.get_scale_3d(id)
    }

    #[inline]
    pub fn set_scale_3d(&mut self, id: NodeId, scale: Vec3) {
        self.tree.set_scale_3d(id, scale);
    }

    #[inline]
    pub fn get_global_position_3d(&self, id: NodeId) -> Vec3 {
        self.tree.get_global_position_3d(id)
    }

    #[inline]
    pub fn get_global_matrix_3d(&self, id: NodeId) -> Mat4 {
        self.tree.get_global_matrix_3d(id)
    }

    #[inline]
    pub fn my_position_3d(&self) -> Vec3 {
        self.tree.get_position_3d(self.current_id)
    }

    #[inline]
    pub fn set_my_position_3d(&mut self, pos: Vec3) {
        self.tree.set_position_3d(self.current_id, pos);
    }

    #[inline]
    pub fn my_rotation_3d(&self) -> Vec3 {
        self.tree.get_rotation_3d(self.current_id)
    }

    #[inline]
    pub fn set_my_rotation_3d(&mut self, rot_rad: Vec3) {
        self.tree.set_rotation_3d(self.current_id, rot_rad);
    }

    #[inline]
    pub fn my_global_position_3d(&self) -> Vec3 {
        self.tree.get_global_position_3d(self.current_id)
    }

    #[inline]
    pub fn my_global_matrix_3d(&self) -> Mat4 {
        self.tree.get_global_matrix_3d(self.current_id)
    }

    #[inline]
    pub fn queue_free(&mut self, id: NodeId) {
        self.tree.queue_free(id);
    }
}

pub trait Node: Any {
    fn name(&self) -> &str;
    fn set_name(&mut self, name: &str);

    #[allow(unused_variables)]
    fn enter_tree(&mut self, ctx: &mut NodeContext) {}

    #[allow(unused_variables)]
    fn ready(&mut self, ctx: &mut NodeContext) {}

    #[allow(unused_variables)]
    fn process(&mut self, ctx: &mut NodeContext, delta: f32) {}

    #[allow(unused_variables)]
    fn physics_process(&mut self, ctx: &mut NodeContext, delta: f32) {}

    #[allow(unused_variables)]
    fn draw(&mut self, ctx: &mut NodeContext, canvas: &mut Canvas) {}

    #[allow(unused_variables)]
    fn input(&mut self, ctx: &mut NodeContext, event: &InputEvent) {}

    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;

    fn as_reflect(&self) -> Option<&dyn ReflectNode> {
        None
    }

    fn as_reflect_mut(&mut self) -> Option<&mut dyn ReflectNode> {
        None
    }
}

impl Node for Box<dyn Node> {
    fn name(&self) -> &str {
        (**self).name()
    }

    fn set_name(&mut self, name: &str) {
        (**self).set_name(name);
    }

    fn enter_tree(&mut self, ctx: &mut NodeContext) {
        (**self).enter_tree(ctx);
    }

    fn ready(&mut self, ctx: &mut NodeContext) {
        (**self).ready(ctx);
    }

    fn process(&mut self, ctx: &mut NodeContext, delta: f32) {
        (**self).process(ctx, delta);
    }

    fn physics_process(&mut self, ctx: &mut NodeContext, delta: f32) {
        (**self).physics_process(ctx, delta);
    }

    fn draw(&mut self, ctx: &mut NodeContext, canvas: &mut Canvas) {
        (**self).draw(ctx, canvas);
    }

    fn input(&mut self, ctx: &mut NodeContext, event: &InputEvent) {
        (**self).input(ctx, event);
    }

    fn as_any(&self) -> &dyn Any {
        (**self).as_any()
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        (**self).as_any_mut()
    }

    fn as_reflect(&self) -> Option<&dyn ReflectNode> {
        (**self).as_reflect()
    }

    fn as_reflect_mut(&mut self) -> Option<&mut dyn ReflectNode> {
        (**self).as_reflect_mut()
    }
}
