use nodus_engine::prelude::*;
use std::any::Any;
use std::cell::RefCell;
use std::env;
use std::rc::Rc;

const RES_PRESETS: &[(usize, usize, &str)] = &[
    (640, 360, "360p"),
    (800, 450, "450p"),
    (960, 540, "540p"),
    (1280, 720, "720p"),
    (1600, 900, "900p"),
    (1920, 1080, "1080p"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum GamePhase {
    CollectCrystals,
    DefeatBoss,
    Victory,
    GameOver,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CameraViewMode {
    ThirdPerson,
    FirstPerson,
}

#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Eq)]
enum TexKind {
    MossyFloor,
    StoneBrick,
    CrateWood,
    LavaGlow,
    CrystalCyan,
    Checker,
    WaterCaustics,
}

#[derive(Clone)]
struct StaticBlock {
    pos: Vec3,
    half_extents: Vec3,
    mesh: Mesh3D,
    material: Material3D,
    is_wall: bool,
}

#[derive(Clone)]
struct MovingPlatform {
    origin: Vec3,
    pos: Vec3,
    prev_pos: Vec3,
    half_extents: Vec3,
    amplitude: Vec3,
    speed: f32,
    phase: f32,
    mesh: Mesh3D,
    material: Material3D,
}

#[derive(Clone)]
struct PhysicsCrate {
    body: RigidBody3D,
    hp: f32,
    flash_timer: f32,
    was_submerged: bool,
    alive: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PickupKind {
    ChronoCrystal,
    HealthOrb,
    EnergyOrb,
}

#[derive(Clone)]
struct Pickup {
    base_pos: Vec3,
    pos: Vec3,
    kind: PickupKind,
    collected: bool,
    spin: f32,
}

struct NpcActor {
    name: &'static str,
    motor: CharacterMotor3D,
    brain: NpcBrain,
    skeleton: Skeleton,
    animator: HumanoidAnimator,
    attachments: Vec<BoneAttachment>,
    hp: f32,
    max_hp: f32,
    hit_flash: f32,
    recoil: f32,
    upper_action: UpperBodyAction,
    prev_yaw: f32,
    phase_two: bool,
    summoned_adds: bool,
    active: bool,
    alive: bool,
    death_timer: f32,
}

#[derive(Clone)]
struct Projectile {
    pos: Vec3,
    vel: Vec3,
    owner_team: Team,
    radius: f32,
    damage: f32,
    life: f32,
    color: Color,
    was_submerged: bool,
}

#[derive(Clone)]
struct Particle3D {
    pos: Vec3,
    vel: Vec3,
    size: f32,
    color: Color,
    life: f32,
    max_life: f32,
    gravity: f32,
}

#[derive(Clone)]
struct ShockwaveRing {
    center: Vec3,
    radius: f32,
    max_radius: f32,
    life: f32,
    max_life: f32,
    color: Color,
}

#[derive(Clone, Copy)]
enum UiAction {
    SetRes(usize),
    ToggleWater,
    ToggleBones,
    ToggleCamera,
    ToggleFog,
    Resume,
    Restart,
}

struct SharedGame {
    phase: GamePhase,
    cam_mode: CameraViewMode,
    menu_open: bool,
    fog_enabled: bool,
    water_enabled: bool,
    bone_debug: bool,
    res_index: usize,
    pending_res_change: Option<(usize, usize)>,
    ui_buttons: Vec<(Rect2, UiAction)>,

    // Player Physics + Rigged Skeleton
    player_motor: CharacterMotor3D,
    player_skeleton: Skeleton,
    player_animator: HumanoidAnimator,
    player_attachments: Vec<BoneAttachment>,
    player_prev_yaw: f32,
    player_recoil: f32,
    player_melee_timer: f32,
    player_pulse_anim: f32,
    player_squash_pending: f32,
    hp: f32,
    max_hp: f32,
    stamina: f32,
    max_stamina: f32,
    oxygen: f32,
    max_oxygen: f32,
    player_in_water: bool,
    player_head_underwater: bool,
    swim_ripple_cd: f32,
    invuln_timer: f32,
    hurt_flash: f32,
    fire_cd: f32,
    pulse_cd: f32,
    pulse_max_cd: f32,
    melee_cd: f32,
    score: u32,
    combo: u32,
    combo_timer: f32,
    crystals_collected: usize,
    total_crystals: usize,

    // Feedback banners & Ally dialogue
    toast_text: String,
    toast_timer: f32,
    toast_color: Color,
    dialogue_idx: usize,
    near_ally: bool,
    ally_name: String,

    // Orbit camera
    cam_yaw: f32,
    cam_pitch: f32,
    cam_dist: f32,
    cam_pos: Vec3,
    cam_look: Vec3,
    cam_shake: f32,

    // World & Dynamic Objects
    blocks: Vec<StaticBlock>,
    platforms: Vec<MovingPlatform>,
    crates: Vec<PhysicsCrate>,
    lagoon: WaterVolume3D,
    lagoon_mesh: Mesh3D,
    lagoon_mat: Material3D,
    gate_active: bool,
    gate_pos: Vec3,
    gate_half: Vec3,
    torches: Vec<Vec3>,
    pickups: Vec<Pickup>,
    npcs: Vec<NpcActor>,
    sounds: Vec<SoundEvent>,
    projectiles: Vec<Projectile>,
    particles: Vec<Particle3D>,
    shockwaves: Vec<ShockwaveRing>,
    sky: SkySettings,

    // Cached textures & meshes
    tex_moss: Rc<Texture>,
    tex_stone: Rc<Texture>,
    tex_crate: Rc<Texture>,
    tex_lava: Rc<Texture>,
    tex_crystal: Rc<Texture>,
    tex_checker: Rc<Texture>,
    tex_water: Rc<Texture>,
    mesh_cube: Mesh3D,
    mesh_sphere: Mesh3D,
    mesh_torus: Mesh3D,
    mesh_pyramid: Mesh3D,
    mesh_cylinder: Mesh3D,
    mesh_capsule: Mesh3D,
    last_triangles_drawn: usize,
}

impl SharedGame {
    fn new(initial_res_index: usize, water_enabled: bool, bone_debug: bool) -> Self {
        let tex_moss = Rc::new(Texture::mossy_floor(128));
        let tex_stone = Rc::new(Texture::stone_brick(128));
        let tex_crate = Rc::new(Texture::crate_wood(128));
        let tex_lava = Rc::new(Texture::lava_glow(128));
        let tex_crystal = Rc::new(Texture::crystal_facets(128, Color::rgb(70, 235, 255)));
        let tex_checker = Rc::new(Texture::checkerboard(
            128,
            16,
            Color::rgb(205, 212, 224),
            Color::rgb(78, 86, 102),
        ));
        let tex_water = Rc::new(Texture::water_caustics(128));

        let mut lagoon = WaterVolume3D::new(
            Vec3::new(-9.75, -1.275, 10.25),
            Vec3::new(6.25, 1.125, 5.75),
        );
        lagoon.wave_amplitude = 0.13;
        lagoon.wave_speed = 1.7;
        lagoon.flow_velocity = Vec3::new(0.45, 0.0, -0.25);

        let lagoon_mat = Material3D {
            albedo: Color::WHITE,
            texture: Some(tex_water.clone()),
            uv_scale: Vec2::new(2.5, 2.5),
            opacity: 0.66,
            fresnel: 0.42,
            specular: 0.95,
            shininess: 56.0,
            bilinear: true,
            double_sided: true,
            shading: ShadingMode::Gouraud,
            ..Default::default()
        };

        let start_pos = Vec3::new(0.0, 1.15, 12.2);
        let player_motor = CharacterMotor3D::new(start_pos, MotorConfig::default());
        let player_skeleton = Skeleton::humanoid(1.0);
        let player_attachments = build_humanoid_attachments(
            Color::rgb(64, 148, 232),
            Color::rgb(36, 44, 58),
            Color::CYAN,
            1.0,
            true,
        );

        let mut g = Self {
            phase: GamePhase::CollectCrystals,
            cam_mode: CameraViewMode::ThirdPerson,
            menu_open: false,
            fog_enabled: true,
            water_enabled,
            bone_debug,
            res_index: initial_res_index.min(RES_PRESETS.len() - 1),
            pending_res_change: None,
            ui_buttons: Vec::new(),

            player_motor,
            player_skeleton,
            player_animator: HumanoidAnimator::new(),
            player_attachments,
            player_prev_yaw: 0.0,
            player_recoil: 0.0,
            player_melee_timer: 0.0,
            player_pulse_anim: 0.0,
            player_squash_pending: 0.0,
            hp: 100.0,
            max_hp: 100.0,
            stamina: 100.0,
            max_stamina: 100.0,
            oxygen: 100.0,
            max_oxygen: 100.0,
            player_in_water: false,
            player_head_underwater: false,
            swim_ripple_cd: 0.0,
            invuln_timer: 0.0,
            hurt_flash: 0.0,
            fire_cd: 0.0,
            pulse_cd: 0.0,
            pulse_max_cd: 3.0,
            melee_cd: 0.0,
            score: 0,
            combo: 1,
            combo_timer: 0.0,
            crystals_collected: 0,
            total_crystals: 3,

            toast_text: String::new(),
            toast_timer: 0.0,
            toast_color: Color::CYAN,
            dialogue_idx: 0,
            near_ally: false,
            ally_name: String::new(),

            cam_yaw: 0.0,
            cam_pitch: 0.30,
            cam_dist: 6.2,
            cam_pos: Vec3::new(0.0, 3.8, 17.8),
            cam_look: Vec3::new(0.0, 1.8, 12.0),
            cam_shake: 0.0,

            blocks: Vec::new(),
            platforms: Vec::new(),
            crates: Vec::new(),
            lagoon,
            lagoon_mesh: Mesh3D::plane(12.5, 11.5, 16, 16, 2.5),
            lagoon_mat,
            gate_active: true,
            gate_pos: Vec3::new(0.0, 2.2, -13.0),
            gate_half: Vec3::new(3.2, 2.2, 0.35),
            torches: Vec::new(),
            pickups: Vec::new(),
            npcs: Vec::new(),
            sounds: Vec::new(),
            projectiles: Vec::new(),
            particles: Vec::new(),
            shockwaves: Vec::new(),
            sky: SkySettings {
                top_color: Color::rgb(16, 28, 56),
                horizon_color: Color::rgb(62, 92, 130),
                bottom_color: Color::rgb(20, 18, 26),
                sun_dir: Some(Vec3::new(0.45, 0.72, 0.42).normalized()),
                sun_color: Color::rgb(255, 224, 150),
            },

            tex_moss,
            tex_stone,
            tex_crate,
            tex_lava,
            tex_crystal,
            tex_checker,
            tex_water,
            mesh_cube: Mesh3D::cube(Vec3::ONE),
            mesh_sphere: Mesh3D::sphere(0.5, 4, 6),
            mesh_torus: Mesh3D::torus(0.55, 0.14, 10, 5),
            mesh_pyramid: Mesh3D::pyramid(1.0, 1.0),
            mesh_cylinder: Mesh3D::cylinder(0.5, 0.5, 1.0, 8),
            mesh_capsule: Mesh3D::capsule(0.35, 0.85, 3, 7),
            last_triangles_drawn: 0,
        };
        g.reset_world();
        g
    }

    fn set_toast(&mut self, msg: &str, secs: f32, color: Color) {
        self.toast_text = msg.to_string();
        self.toast_timer = secs;
        self.toast_color = color;
    }

    fn emit_sound(&mut self, position: Vec3, radius: f32, team: Team, priority: f32) {
        self.sounds.push(SoundEvent {
            position,
            radius,
            team,
            priority,
        });
    }

    fn get_tex(&self, kind: TexKind) -> Rc<Texture> {
        match kind {
            TexKind::MossyFloor => self.tex_moss.clone(),
            TexKind::StoneBrick => self.tex_stone.clone(),
            TexKind::CrateWood => self.tex_crate.clone(),
            TexKind::LavaGlow => self.tex_lava.clone(),
            TexKind::CrystalCyan => self.tex_crystal.clone(),
            TexKind::Checker => self.tex_checker.clone(),
            TexKind::WaterCaustics => self.tex_water.clone(),
        }
    }

    fn add_block(
        &mut self,
        pos: Vec3,
        size: Vec3,
        tex: TexKind,
        tint: Color,
        uv_scale: Vec2,
        is_wall: bool,
    ) {
        let mut mat = Material3D::textured(self.get_tex(tex));
        mat.albedo = tint;
        mat.uv_scale = uv_scale;
        mat.specular = 0.15;
        self.blocks.push(StaticBlock {
            pos,
            half_extents: size * 0.5,
            mesh: Mesh3D::cube(size),
            material: mat,
            is_wall,
        });
    }

    fn add_npc(
        &mut self,
        name: &'static str,
        role: NpcRole,
        team: Team,
        pos: Vec3,
        waypoints: Vec<Vec3>,
        hp: f32,
        scale: f32,
        primary: Color,
        secondary: Color,
        accent: Color,
        has_rifle: bool,
        active: bool,
    ) {
        let mut cfg = MotorConfig::default();
        cfg.standing_height = 1.75 * scale;
        cfg.crouch_height = 1.10 * scale;
        cfg.radius = 0.40 * scale;
        cfg.can_wall_jump = false;
        cfg.can_double_jump = false;
        cfg.can_mantle = matches!(role, NpcRole::Striker | NpcRole::FriendlyScout);
        match role {
            NpcRole::Striker => {
                cfg.walk_speed = 6.6;
                cfg.sprint_speed = 10.6;
            }
            NpcRole::Sentinel | NpcRole::FriendlyScout => {
                cfg.walk_speed = 5.4;
                cfg.sprint_speed = 8.4;
            }
            NpcRole::Warden => {
                cfg.walk_speed = 4.6;
                cfg.sprint_speed = 7.4;
                cfg.fall_damage_scale = 2.6;
            }
            NpcRole::Boss => {
                cfg.walk_speed = 5.2;
                cfg.sprint_speed = 8.8;
                cfg.fall_damage_scale = 2.0;
            }
        }

        let mut sk = Skeleton::humanoid(scale);
        sk.compute_world_matrices(Mat4::from_translation(pos));
        self.npcs.push(NpcActor {
            name,
            motor: CharacterMotor3D::new(pos, cfg),
            brain: NpcBrain::new(role, team, waypoints),
            skeleton: sk,
            animator: HumanoidAnimator::new(),
            attachments: build_humanoid_attachments(primary, secondary, accent, scale, has_rifle),
            hp,
            max_hp: hp,
            hit_flash: 0.0,
            recoil: 0.0,
            upper_action: UpperBodyAction::None,
            prev_yaw: 0.0,
            phase_two: false,
            summoned_adds: false,
            active,
            alive: true,
            death_timer: 3.5,
        });
    }

    fn rebuild_lagoon_mesh(&mut self, total_t: f32) {
        if !self.water_enabled {
            return;
        }
        let sx = 14usize;
        let sz = 14usize;
        let cols = sx + 1;
        let rows = sz + 1;
        let width = self.lagoon.half_extents.x * 2.0;
        let depth = self.lagoon.half_extents.z * 2.0;
        let cx = self.lagoon.center.x;
        let cz = self.lagoon.center.z;
        let base_y = self.lagoon.base_surface_y();
        let amp = self.lagoon.wave_amplitude.max(0.01);

        let mut verts = Vec::with_capacity(cols * rows);
        let flow_u = total_t * 0.08;
        let flow_v = -total_t * 0.05;

        for iz in 0..rows {
            let tz = iz as f32 / sz as f32;
            let wz = cz + (tz - 0.5) * depth;
            for ix in 0..cols {
                let tx = ix as f32 / sx as f32;
                let wx = cx + (tx - 0.5) * width;
                let wy = self.lagoon.surface_height(wx, wz, total_t);
                let dy = wy - base_y;
                let n = self.lagoon.surface_normal(wx, wz, total_t);

                let crest = ((dy / amp) * 0.5 + 0.5).clamp(0.0, 1.0);
                let mut col = Color::rgb(
                    (32.0 + crest * 70.0) as u8,
                    (138.0 + crest * 88.0) as u8,
                    (188.0 + crest * 62.0) as u8,
                );
                if crest > 0.74 {
                    col = Color::rgb(200, 240, 255);
                }

                verts.push(Vertex3D::new(
                    Vec3::new(wx, wy, wz),
                    n,
                    Vec2::new(tx + flow_u, tz + flow_v),
                    col,
                ));
            }
        }

        let mut indices = Vec::with_capacity(sx * sz * 2);
        for iz in 0..sz {
            for ix in 0..sx {
                let a = iz * cols + ix;
                let b = a + 1;
                let c = (iz + 1) * cols + ix;
                let d = c + 1;
                indices.push([a, c, d]);
                indices.push([a, d, b]);
            }
        }

        self.lagoon_mesh = Mesh3D::new(verts, indices);
    }

    fn reset_world(&mut self) {
        self.phase = GamePhase::CollectCrystals;
        self.menu_open = false;
        self.player_motor.reset(Vec3::new(0.0, 1.15, 12.2));
        self.player_animator = HumanoidAnimator::new();
        self.player_skeleton.reset_to_bind_pose();
        self.player_prev_yaw = 0.0;
        self.player_recoil = 0.0;
        self.player_melee_timer = 0.0;
        self.player_pulse_anim = 0.0;
        self.player_squash_pending = 0.0;
        self.hp = self.max_hp;
        self.stamina = self.max_stamina;
        self.oxygen = self.max_oxygen;
        self.player_in_water = false;
        self.player_head_underwater = false;
        self.swim_ripple_cd = 0.0;
        self.invuln_timer = 0.0;
        self.hurt_flash = 0.0;
        self.fire_cd = 0.0;
        self.pulse_cd = 0.0;
        self.melee_cd = 0.0;
        self.score = 0;
        self.combo = 1;
        self.combo_timer = 0.0;
        self.crystals_collected = 0;
        self.cam_yaw = 0.0;
        self.cam_pitch = 0.30;
        self.cam_shake = 0.0;
        self.gate_active = true;
        self.lagoon.ripples.clear();
        self.toast_text.clear();
        self.toast_timer = 0.0;
        self.dialogue_idx = 0;

        self.blocks.clear();
        self.platforms.clear();
        self.crates.clear();
        self.torches.clear();
        self.pickups.clear();
        self.npcs.clear();
        self.sounds.clear();
        self.projectiles.clear();
        self.particles.clear();
        self.shockwaves.clear();

        // 1. Modular Courtyard Floor around the South-West Sunken Basin (x in [-16.0, -3.5], z in [4.5, 16.0])
        self.add_block(
            Vec3::new(6.75, -0.5, 2.0),
            Vec3::new(20.5, 1.0, 30.0),
            TexKind::MossyFloor,
            Color::WHITE,
            Vec2::new(6.0, 8.0),
            false,
        );
        self.add_block(
            Vec3::new(-10.25, -0.5, -4.25),
            Vec3::new(13.5, 1.0, 17.5),
            TexKind::MossyFloor,
            Color::WHITE,
            Vec2::new(4.0, 5.0),
            false,
        );
        self.add_block(
            Vec3::new(-16.5, -0.5, 10.75),
            Vec3::new(1.0, 1.0, 12.5),
            TexKind::StoneBrick,
            Color::rgb(175, 185, 195),
            Vec2::new(1.0, 4.0),
            false,
        );
        self.add_block(
            Vec3::new(-9.75, -0.5, 16.5),
            Vec3::new(12.5, 1.0, 1.0),
            TexKind::StoneBrick,
            Color::rgb(175, 185, 195),
            Vec2::new(4.0, 1.0),
            false,
        );
        // Sunken Basin Stone Bed (top at y = -2.4) & Ruin Pedestals
        self.add_block(
            Vec3::new(-9.75, -2.65, 10.25),
            Vec3::new(13.2, 0.5, 12.2),
            TexKind::MossyFloor,
            Color::rgb(115, 145, 140),
            Vec2::new(4.0, 4.0),
            false,
        );
        self.add_block(
            Vec3::new(-11.0, -1.65, 10.5),
            Vec3::new(1.4, 1.5, 1.4),
            TexKind::StoneBrick,
            Color::rgb(135, 155, 168),
            Vec2::new(1.0, 1.0),
            false,
        );
        self.add_block(
            Vec3::new(-13.8, -2.05, 13.5),
            Vec3::new(2.2, 0.7, 2.2),
            TexKind::StoneBrick,
            Color::rgb(150, 175, 190),
            Vec2::new(1.0, 1.0),
            false,
        );
        for step in 0..4 {
            let y_top = -0.5 - step as f32 * 0.48;
            self.add_block(
                Vec3::new(-4.3 - step as f32 * 0.85, y_top - 0.25, 8.0),
                Vec3::new(0.9, 0.5, 2.6),
                TexKind::StoneBrick,
                Color::rgb(160, 178, 188),
                Vec2::new(1.0, 1.0),
                false,
            );
        }

        // North Sanctum Arena Floor
        self.add_block(
            Vec3::new(0.0, -0.5, -21.0),
            Vec3::new(22.0, 1.0, 16.0),
            TexKind::Checker,
            Color::rgb(175, 185, 210),
            Vec2::new(4.0, 4.0),
            false,
        );

        // Lava Chasm on East + Shrine Island
        let mut lava_mat = Material3D::textured(self.tex_lava.clone());
        lava_mat.emissive = Color::rgb(120, 35, 8);
        lava_mat.unlit = true;
        lava_mat.uv_scale = Vec2::new(4.0, 8.0);
        self.blocks.push(StaticBlock {
            pos: Vec3::new(22.5, -2.2, 0.0),
            half_extents: Vec3::new(6.0, 0.3, 15.0),
            mesh: Mesh3D::cube(Vec3::new(12.0, 0.6, 30.0)),
            material: lava_mat,
            is_wall: false,
        });
        self.add_block(
            Vec3::new(26.5, 0.5, 0.0),
            Vec3::new(5.5, 2.0, 7.0),
            TexKind::StoneBrick,
            Color::rgb(210, 220, 235),
            Vec2::new(2.0, 2.0),
            false,
        );

        // 2. Perimeter Walls & Sanctum Gate Frame
        self.add_block(
            Vec3::new(0.0, 2.5, 17.5),
            Vec3::new(34.0, 5.0, 1.2),
            TexKind::StoneBrick,
            Color::rgb(185, 190, 200),
            Vec2::new(8.0, 2.0),
            true,
        );
        self.add_block(
            Vec3::new(-17.5, 2.5, 2.0),
            Vec3::new(1.2, 5.0, 31.0),
            TexKind::StoneBrick,
            Color::rgb(185, 190, 200),
            Vec2::new(8.0, 2.0),
            true,
        );
        self.add_block(
            Vec3::new(17.5, 2.5, 10.5),
            Vec3::new(1.2, 5.0, 14.0),
            TexKind::StoneBrick,
            Color::rgb(185, 190, 200),
            Vec2::new(4.0, 2.0),
            true,
        );
        self.add_block(
            Vec3::new(17.5, 2.5, -9.5),
            Vec3::new(1.2, 5.0, 8.0),
            TexKind::StoneBrick,
            Color::rgb(185, 190, 200),
            Vec2::new(3.0, 2.0),
            true,
        );
        self.add_block(
            Vec3::new(-10.0, 2.5, -13.0),
            Vec3::new(13.6, 5.0, 1.2),
            TexKind::StoneBrick,
            Color::rgb(165, 175, 198),
            Vec2::new(4.0, 2.0),
            true,
        );
        self.add_block(
            Vec3::new(10.0, 2.5, -13.0),
            Vec3::new(13.6, 5.0, 1.2),
            TexKind::StoneBrick,
            Color::rgb(165, 175, 198),
            Vec2::new(4.0, 2.0),
            true,
        );
        self.add_block(
            Vec3::new(-11.5, 2.8, -21.0),
            Vec3::new(1.2, 5.6, 16.0),
            TexKind::StoneBrick,
            Color::rgb(160, 170, 195),
            Vec2::new(5.0, 2.0),
            true,
        );
        self.add_block(
            Vec3::new(11.5, 2.8, -21.0),
            Vec3::new(1.2, 5.6, 16.0),
            TexKind::StoneBrick,
            Color::rgb(160, 170, 195),
            Vec2::new(5.0, 2.0),
            true,
        );
        self.add_block(
            Vec3::new(0.0, 2.8, -29.5),
            Vec3::new(24.0, 5.6, 1.2),
            TexKind::StoneBrick,
            Color::rgb(160, 170, 195),
            Vec2::new(7.0, 2.0),
            true,
        );

        // 3. Central Obelisk Pedestal & Watchtower Pillars
        self.add_block(
            Vec3::new(0.0, 0.45, 1.5),
            Vec3::new(4.0, 0.9, 4.0),
            TexKind::StoneBrick,
            Color::rgb(190, 195, 205),
            Vec2::new(2.0, 1.0),
            false,
        );
        self.add_block(
            Vec3::new(0.0, 2.1, 1.5),
            Vec3::new(1.5, 2.6, 1.5),
            TexKind::StoneBrick,
            Color::rgb(210, 215, 225),
            Vec2::new(1.0, 2.0),
            true,
        );
        for p in [
            Vec3::new(-7.5, 2.2, 2.5),
            Vec3::new(7.5, 2.2, 7.0),
            Vec3::new(-7.5, 2.2, -5.5),
            Vec3::new(7.5, 2.2, -5.5),
        ] {
            self.add_block(
                p,
                Vec3::new(1.8, 4.4, 1.8),
                TexKind::StoneBrick,
                Color::rgb(195, 198, 210),
                Vec2::new(1.0, 2.5),
                true,
            );
            self.torches.push(p + Vec3::new(0.0, 2.6, 0.0));
        }
        self.torches.push(Vec3::new(-3.4, 3.2, -12.1));
        self.torches.push(Vec3::new(3.4, 3.2, -12.1));

        // 4. Elevated West Rampart + Sky Bridge
        self.add_block(
            Vec3::new(-12.5, 1.0, -2.0),
            Vec3::new(6.0, 2.0, 9.0),
            TexKind::StoneBrick,
            Color::rgb(195, 205, 215),
            Vec2::new(3.0, 4.0),
            false,
        );
        for step in 0..5 {
            let sy = (step as f32 + 1.0) * 0.4;
            self.add_block(
                Vec3::new(-12.5, sy * 0.5, 3.1 + (4 - step) as f32 * 0.85),
                Vec3::new(3.4, sy, 0.9),
                TexKind::StoneBrick,
                Color::rgb(185, 192, 200),
                Vec2::new(1.5, 1.0),
                false,
            );
        }
        self.add_block(
            Vec3::new(-6.0, 3.2, -8.5),
            Vec3::new(5.5, 0.6, 4.5),
            TexKind::Checker,
            Color::rgb(160, 210, 235),
            Vec2::new(2.0, 2.0),
            false,
        );
        self.add_block(
            Vec3::new(0.0, 3.8, -8.5),
            Vec3::new(4.8, 0.6, 4.0),
            TexKind::Checker,
            Color::rgb(160, 210, 235),
            Vec2::new(2.0, 2.0),
            false,
        );

        // 4b. South-East Parkour & Fall-Test Spire (Step-up Stairs, Crouch Tunnel, Wall-Jump Chute, High Deck)
        // Stepped stairs ascending toward crouch tunnel
        for s in 0..4 {
            let sy = (s as f32 + 1.0) * 0.42;
            self.add_block(
                Vec3::new(6.2 + s as f32 * 0.88, sy * 0.5, 13.5),
                Vec3::new(0.92, sy, 2.6),
                TexKind::StoneBrick,
                Color::rgb(180, 192, 205),
                Vec2::new(1.0, 1.0),
                false,
            );
        }
        // Crouch Tunnel (ground passage between z=9..12 at x=9.5..12.5 with low roof at y=1.35..2.05)
        self.add_block(
            Vec3::new(11.0, 1.75, 10.6),
            Vec3::new(3.6, 0.8, 3.2),
            TexKind::Checker,
            Color::rgb(155, 195, 225),
            Vec2::new(2.0, 2.0),
            false,
        );
        // Mantle ledge block (height = 1.45m, easy run+jump auto-mantle test)
        self.add_block(
            Vec3::new(11.0, 0.725, 14.5),
            Vec3::new(2.8, 1.45, 2.2),
            TexKind::StoneBrick,
            Color::rgb(190, 205, 220),
            Vec2::new(1.5, 1.0),
            false,
        );
        // Wall-Jump Chute Walls (West wall at x=12.4, East wall at x=15.4 -> 3.0m wide chute)
        self.add_block(
            Vec3::new(12.2, 4.4, 7.6),
            Vec3::new(0.7, 6.2, 4.2),
            TexKind::Checker,
            Color::rgb(130, 175, 215),
            Vec2::new(2.0, 3.0),
            true,
        );
        self.add_block(
            Vec3::new(15.6, 4.4, 7.6),
            Vec3::new(0.7, 6.2, 4.2),
            TexKind::Checker,
            Color::rgb(130, 175, 215),
            Vec2::new(2.0, 3.0),
            true,
        );
        // High Observation / Fall-Test Deck at y = 7.8m (jump down & press Ctrl before landing to Tactical Roll!)
        self.add_block(
            Vec3::new(13.9, 7.55, 4.6),
            Vec3::new(4.4, 0.5, 3.8),
            TexKind::Checker,
            Color::rgb(120, 220, 240),
            Vec2::new(2.0, 2.0),
            false,
        );

        // 5. Moving Platforms
        let mut plat_mat = Material3D::textured(self.tex_checker.clone());
        plat_mat.albedo = Color::rgb(90, 210, 240);
        plat_mat.emissive = Color::rgb(12, 36, 48);
        plat_mat.uv_scale = Vec2::new(2.0, 2.0);
        for (orig, size, amp, spd, ph) in [
            (Vec3::new(20.0, 0.3, 0.0), Vec3::new(3.2, 0.5, 3.2), Vec3::new(2.2, 0.0, 2.4), 1.25, 0.0),
            (Vec3::new(-11.2, 2.5, -7.2), Vec3::new(3.2, 0.5, 3.2), Vec3::new(0.0, 0.9, 1.2), 1.35, 1.2),
            (Vec3::new(5.0, 1.6, 2.0), Vec3::new(3.0, 0.5, 3.0), Vec3::new(3.0, 0.4, 0.0), 1.1, 2.5),
        ] {
            self.platforms.push(MovingPlatform {
                origin: orig,
                pos: orig,
                prev_pos: orig,
                half_extents: size * 0.5,
                amplitude: amp,
                speed: spd,
                phase: ph,
                mesh: Mesh3D::cube(size),
                material: plat_mat.clone(),
            });
        }

        // 6. Dynamic RigidBody3D Physics Crates (stackable + pushable + shootable + buoyant when water enabled!)
        let crate_specs = [
            // Courtyard 2-high stack
            (Vec3::new(4.2, 0.65, 8.8), Vec3::splat(0.55), 14.0),
            (Vec3::new(4.35, 1.80, 8.85), Vec3::splat(0.50), 10.0),
            // Scattered tactical crates
            (Vec3::new(-3.2, 0.65, 3.2), Vec3::splat(0.55), 14.0),
            (Vec3::new(-12.5, 2.65, -2.5), Vec3::splat(0.55), 12.0),
            (Vec3::new(6.0, 0.65, -9.5), Vec3::splat(0.55), 14.0),
            // Lagoon / Basin crates (buoyant when water is ON, resting on stone bed when OFF)
            (Vec3::new(-6.8, -0.4, 7.6), Vec3::new(0.60, 0.50, 0.60), 10.0),
            (Vec3::new(-9.6, -0.4, 11.8), Vec3::new(0.60, 0.50, 0.60), 10.0),
            (Vec3::new(-12.6, -0.4, 8.6), Vec3::new(0.60, 0.50, 0.60), 10.0),
        ];
        for (pos, he, mass) in crate_specs {
            self.crates.push(PhysicsCrate {
                body: RigidBody3D::new_box(pos, he, mass),
                hp: 45.0,
                flash_timer: 0.0,
                was_submerged: false,
                alive: true,
            });
        }

        // 7. 3 Chrono Crystals (Sky Bridge, Sunken Basin Ruin, East Lava Shrine)
        for cp in [
            Vec3::new(0.0, 5.1, -8.5),
            Vec3::new(-13.8, -1.05, 13.5),
            Vec3::new(26.5, 2.6, 0.0),
        ] {
            self.pickups.push(Pickup {
                base_pos: cp,
                pos: cp,
                kind: PickupKind::ChronoCrystal,
                collected: false,
                spin: 0.0,
            });
        }
        // Bonus Healing Orb atop High Observation Deck (y = 8.4)
        self.pickups.push(Pickup {
            base_pos: Vec3::new(13.9, 8.45, 4.6),
            pos: Vec3::new(13.9, 8.45, 4.6),
            kind: PickupKind::HealthOrb,
            collected: false,
            spin: 0.0,
        });

        // 8. 15-Bone Rigged NPCs (Friendly Scout + Hostile Strikers / Sentinels / Warden / Boss)
        self.add_npc(
            "Kael - Vanguard Scout",
            NpcRole::FriendlyScout,
            Team::Friendly,
            Vec3::new(3.2, 1.0, 12.2),
            vec![Vec3::new(3.2, 1.0, 12.2)],
            200.0,
            1.0,
            Color::rgb(64, 190, 175),
            Color::rgb(44, 54, 68),
            Color::rgb(130, 255, 230),
            true,
            true,
        );

        // 2 Agile Melee Strikers
        self.add_npc(
            "Citadel Striker",
            NpcRole::Striker,
            Team::Hostile,
            Vec3::new(5.5, 1.0, 3.8),
            vec![Vec3::new(2.0, 1.0, 4.5), Vec3::new(8.5, 1.0, 4.0)],
            65.0,
            0.96,
            Color::rgb(205, 58, 64),
            Color::rgb(42, 34, 40),
            Color::rgb(255, 185, 65),
            false,
            true,
        );
        self.add_npc(
            "Rampart Striker",
            NpcRole::Striker,
            Team::Hostile,
            Vec3::new(-12.5, 3.0, -2.0),
            vec![Vec3::new(-14.0, 3.0, -4.5), Vec3::new(-11.0, 3.0, 1.2)],
            65.0,
            0.96,
            Color::rgb(205, 58, 64),
            Color::rgb(42, 34, 40),
            Color::rgb(255, 185, 65),
            false,
            true,
        );

        // 2 Ranged Sentinels
        self.add_npc(
            "Courtyard Sentinel",
            NpcRole::Sentinel,
            Team::Hostile,
            Vec3::new(10.0, 1.0, -4.5),
            vec![Vec3::new(10.0, 1.0, -8.5), Vec3::new(10.0, 1.0, 1.0)],
            75.0,
            1.02,
            Color::rgb(132, 118, 175),
            Color::rgb(40, 42, 54),
            Color::rgb(255, 92, 92),
            true,
            true,
        );
        self.add_npc(
            "Bridge Sentinel",
            NpcRole::Sentinel,
            Team::Hostile,
            Vec3::new(-5.8, 4.5, -8.5),
            vec![Vec3::new(-7.4, 4.5, -8.5), Vec3::new(-4.0, 4.5, -8.5)],
            75.0,
            1.02,
            Color::rgb(132, 118, 175),
            Color::rgb(40, 42, 54),
            Color::rgb(255, 92, 92),
            true,
            true,
        );

        // 1 Heavy Gatekeeper Warden (Ground Slam shockwave)
        self.add_npc(
            "Gatekeeper Warden",
            NpcRole::Warden,
            Team::Hostile,
            Vec3::new(0.0, 1.2, -5.5),
            vec![Vec3::new(-3.2, 1.2, -6.5), Vec3::new(3.2, 1.2, -6.5)],
            135.0,
            1.30,
            Color::rgb(165, 108, 68),
            Color::rgb(52, 44, 42),
            Color::rgb(255, 130, 35),
            false,
            true,
        );

        // 1 Chrono Guardian Boss (North Sanctum)
        self.add_npc(
            "Chrono Guardian",
            NpcRole::Boss,
            Team::Hostile,
            Vec3::new(0.0, 1.6, -22.5),
            vec![Vec3::new(-4.0, 1.6, -22.5), Vec3::new(4.0, 1.6, -22.5)],
            360.0,
            1.65,
            Color::rgb(122, 68, 198),
            Color::rgb(34, 24, 52),
            Color::MAGENTA,
            true,
            false,
        );

        self.rebuild_lagoon_mesh(0.0);
    }

    fn collect_solid_colliders(&self, include_crates: bool) -> Vec<(Vec3, Shape3D)> {
        let mut out = Vec::with_capacity(
            self.blocks.len() + self.platforms.len() + self.crates.len() + 1,
        );
        for b in &self.blocks {
            out.push((
                b.pos,
                Shape3D::Box {
                    half_extents: b.half_extents,
                },
            ));
        }
        for p in &self.platforms {
            out.push((
                p.pos,
                Shape3D::Box {
                    half_extents: p.half_extents,
                },
            ));
        }
        if include_crates {
            for c in &self.crates {
                if c.alive {
                    out.push((c.body.position, c.body.shape()));
                }
            }
        }
        if self.gate_active {
            out.push((
                self.gate_pos,
                Shape3D::Box {
                    half_extents: self.gate_half,
                },
            ));
        }
        out
    }

    fn spawn_burst(&mut self, pos: Vec3, count: usize, color: Color, speed: f32, size: f32) {
        for i in 0..count {
            let a = (i as f32 / count.max(1) as f32) * std::f32::consts::TAU;
            let elev = ((i % 3) as f32 - 0.5) * 0.8 + 0.5;
            let dir = Vec3::new(a.cos(), elev, a.sin()).normalized();
            self.particles.push(Particle3D {
                pos,
                vel: dir * speed * (0.6 + (i % 5) as f32 * 0.14),
                size,
                color,
                life: 0.42 + (i % 4) as f32 * 0.1,
                max_life: 0.72,
                gravity: 6.5,
            });
        }
    }

    fn spawn_water_splash(&mut self, pos: Vec3, intensity: f32, total_t: f32) {
        self.lagoon.add_ripple(pos.x, pos.z, total_t, 0.14 * intensity);
        let count = (6.0 + intensity * 8.0).clamp(6.0, 16.0) as usize;
        for i in 0..count {
            let a = (i as f32 / count as f32) * std::f32::consts::TAU;
            let spd = (1.8 + (i % 4) as f32 * 0.8) * intensity;
            self.particles.push(Particle3D {
                pos: Vec3::new(pos.x, self.lagoon.base_surface_y() + 0.08, pos.z),
                vel: Vec3::new(a.cos() * spd * 0.65, 2.8 * intensity, a.sin() * spd * 0.65),
                size: 0.16,
                color: Color::rgb(190, 238, 255),
                life: 0.40,
                max_life: 0.45,
                gravity: 11.0,
            });
        }
    }

    fn damage_player(&mut self, amount: f32, knock: Vec3, ignore_invuln: bool) {
        if (!ignore_invuln && self.invuln_timer > 0.0)
            || self.phase == GamePhase::GameOver
            || self.phase == GamePhase::Victory
        {
            return;
        }
        self.hp = (self.hp - amount).max(0.0);
        if !ignore_invuln {
            self.invuln_timer = 0.50;
            self.player_motor.apply_knockback(knock, 0.16);
        }
        self.hurt_flash = 0.35;
        self.cam_shake = (self.cam_shake + (amount * 0.012).min(0.28)).min(0.35);
        let ppos = self.player_motor.position;
        self.spawn_burst(ppos, 10, Color::RED, 4.5, 0.22);
        if self.hp <= 0.0 {
            self.phase = GamePhase::GameOver;
            self.player_motor.state = CharacterMoveState::Dead;
        }
    }

    fn damage_npc(&mut self, idx: usize, amount: f32, knock: Vec3) {
        let Some(n) = self.npcs.get_mut(idx) else {
            return;
        };
        if !n.alive || n.brain.team != Team::Hostile {
            return;
        }
        n.hp -= amount;
        n.hit_flash = 0.14;
        n.motor.apply_knockback(knock, if n.brain.role == NpcRole::Boss { 0.05 } else { 0.24 });
        if n.brain.role != NpcRole::Boss {
            n.brain.action = NpcActionState::Staggered;
            n.brain.action_timer = 0.24;
        }
        n.brain.receive_ally_callout(self.player_motor.position);

        let epos = n.motor.position;
        let erole = n.brain.role;
        if n.hp <= 0.0 {
            n.alive = false;
            n.death_timer = 3.5;
            n.motor.state = CharacterMoveState::Dead;
            n.brain.action = NpcActionState::DeadRagdoll;
            self.combo_timer = 4.0;
            let base_pts = match erole {
                NpcRole::Striker => 120,
                NpcRole::Sentinel => 150,
                NpcRole::Warden => 260,
                NpcRole::Boss => 1200,
                NpcRole::FriendlyScout => 0,
            };
            self.score += base_pts * self.combo;
            self.combo = (self.combo + 1).min(8);
            self.spawn_burst(
                epos,
                if erole == NpcRole::Boss { 28 } else { 14 },
                if erole == NpcRole::Boss {
                    Color::MAGENTA
                } else {
                    Color::rgb(255, 160, 50)
                },
                6.5,
                0.30,
            );
            if erole == NpcRole::Boss {
                self.phase = GamePhase::Victory;
            }
        }
    }

    fn apply_resolution_index(&mut self, idx: usize) {
        let clamped = idx.min(RES_PRESETS.len() - 1);
        self.res_index = clamped;
        let (w, h, _) = RES_PRESETS[clamped];
        self.pending_res_change = Some((w, h));
    }
}

fn build_humanoid_attachments(
    armor: Color,
    dark: Color,
    visor: Color,
    s: f32,
    has_rifle: bool,
) -> Vec<BoneAttachment> {
    use humanoid_bones::*;
    let mut atts = vec![
        // Hips & Torso
        BoneAttachment {
            bone_idx: HIPS,
            mesh_kind: LimbMeshKind::Cube,
            local_offset: Vec3::new(0.0, 0.02 * s, 0.0),
            local_rot: Vec3::ZERO,
            scale: Vec3::new(0.42 * s, 0.16 * s, 0.28 * s),
            color: dark,
            emissive: Color::BLACK,
            specular: 0.25,
        },
        BoneAttachment {
            bone_idx: SPINE,
            mesh_kind: LimbMeshKind::Cube,
            local_offset: Vec3::new(0.0, 0.11 * s, 0.0),
            local_rot: Vec3::ZERO,
            scale: Vec3::new(0.40 * s, 0.24 * s, 0.25 * s),
            color: dark,
            emissive: Color::BLACK,
            specular: 0.25,
        },
        BoneAttachment {
            bone_idx: CHEST,
            mesh_kind: LimbMeshKind::Cube,
            local_offset: Vec3::new(0.0, 0.12 * s, 0.0),
            local_rot: Vec3::ZERO,
            scale: Vec3::new(0.54 * s, 0.30 * s, 0.32 * s),
            color: armor,
            emissive: Color::BLACK,
            specular: 0.5,
        },
        // Chest reactor core (backside/front indicator)
        BoneAttachment {
            bone_idx: CHEST,
            mesh_kind: LimbMeshKind::Cube,
            local_offset: Vec3::new(0.0, 0.12 * s, -0.17 * s),
            local_rot: Vec3::ZERO,
            scale: Vec3::new(0.20 * s, 0.16 * s, 0.06 * s),
            color: visor,
            emissive: visor,
            specular: 0.8,
        },
        // Head & Visor
        BoneAttachment {
            bone_idx: HEAD,
            mesh_kind: LimbMeshKind::Sphere,
            local_offset: Vec3::new(0.0, 0.11 * s, 0.0),
            local_rot: Vec3::ZERO,
            scale: Vec3::splat(0.36 * s),
            color: armor,
            emissive: Color::BLACK,
            specular: 0.55,
        },
        BoneAttachment {
            bone_idx: HEAD,
            mesh_kind: LimbMeshKind::Cube,
            local_offset: Vec3::new(0.0, 0.11 * s, -0.15 * s),
            local_rot: Vec3::ZERO,
            scale: Vec3::new(0.24 * s, 0.09 * s, 0.10 * s),
            color: visor,
            emissive: visor,
            specular: 0.9,
        },
        // Left & Right Arms
        BoneAttachment {
            bone_idx: UPPER_ARM_L,
            mesh_kind: LimbMeshKind::Cube,
            local_offset: Vec3::new(0.0, -0.14 * s, 0.0),
            local_rot: Vec3::ZERO,
            scale: Vec3::new(0.16 * s, 0.28 * s, 0.16 * s),
            color: armor,
            emissive: Color::BLACK,
            specular: 0.4,
        },
        BoneAttachment {
            bone_idx: FOREARM_L,
            mesh_kind: LimbMeshKind::Cube,
            local_offset: Vec3::new(0.0, -0.13 * s, 0.0),
            local_rot: Vec3::ZERO,
            scale: Vec3::new(0.14 * s, 0.26 * s, 0.14 * s),
            color: dark,
            emissive: Color::BLACK,
            specular: 0.3,
        },
        BoneAttachment {
            bone_idx: UPPER_ARM_R,
            mesh_kind: LimbMeshKind::Cube,
            local_offset: Vec3::new(0.0, -0.14 * s, 0.0),
            local_rot: Vec3::ZERO,
            scale: Vec3::new(0.16 * s, 0.28 * s, 0.16 * s),
            color: armor,
            emissive: Color::BLACK,
            specular: 0.4,
        },
        BoneAttachment {
            bone_idx: FOREARM_R,
            mesh_kind: LimbMeshKind::Cube,
            local_offset: Vec3::new(0.0, -0.13 * s, 0.0),
            local_rot: Vec3::ZERO,
            scale: Vec3::new(0.14 * s, 0.26 * s, 0.14 * s),
            color: dark,
            emissive: Color::BLACK,
            specular: 0.3,
        },
        // Left & Right Legs
        BoneAttachment {
            bone_idx: THIGH_L,
            mesh_kind: LimbMeshKind::Cube,
            local_offset: Vec3::new(0.0, -0.21 * s, 0.0),
            local_rot: Vec3::ZERO,
            scale: Vec3::new(0.19 * s, 0.42 * s, 0.20 * s),
            color: armor,
            emissive: Color::BLACK,
            specular: 0.35,
        },
        BoneAttachment {
            bone_idx: SHIN_L,
            mesh_kind: LimbMeshKind::Cube,
            local_offset: Vec3::new(0.0, -0.20 * s, 0.0),
            local_rot: Vec3::ZERO,
            scale: Vec3::new(0.17 * s, 0.41 * s, 0.20 * s),
            color: dark,
            emissive: Color::BLACK,
            specular: 0.3,
        },
        BoneAttachment {
            bone_idx: THIGH_R,
            mesh_kind: LimbMeshKind::Cube,
            local_offset: Vec3::new(0.0, -0.21 * s, 0.0),
            local_rot: Vec3::ZERO,
            scale: Vec3::new(0.19 * s, 0.42 * s, 0.20 * s),
            color: armor,
            emissive: Color::BLACK,
            specular: 0.35,
        },
        BoneAttachment {
            bone_idx: SHIN_R,
            mesh_kind: LimbMeshKind::Cube,
            local_offset: Vec3::new(0.0, -0.20 * s, 0.0),
            local_rot: Vec3::ZERO,
            scale: Vec3::new(0.17 * s, 0.41 * s, 0.20 * s),
            color: dark,
            emissive: Color::BLACK,
            specular: 0.3,
        },
    ];
    if has_rifle {
        atts.push(BoneAttachment {
            bone_idx: FOREARM_R,
            mesh_kind: LimbMeshKind::Cube,
            local_offset: Vec3::new(0.0, -0.25 * s, -0.18 * s),
            local_rot: Vec3::ZERO,
            scale: Vec3::new(0.12 * s, 0.14 * s, 0.56 * s),
            color: Color::rgb(42, 48, 62),
            emissive: visor,
            specular: 0.6,
        });
    }
    atts
}

#[inline]
fn move_state_to_anim_state(ms: CharacterMoveState, in_water: bool) -> HumanoidAnimState {
    if in_water && !matches!(ms, CharacterMoveState::Dead) {
        return HumanoidAnimState::Swim;
    }
    match ms {
        CharacterMoveState::Idle => HumanoidAnimState::Idle,
        CharacterMoveState::Walk => HumanoidAnimState::Walk,
        CharacterMoveState::Sprint => HumanoidAnimState::Sprint,
        CharacterMoveState::Crouch => HumanoidAnimState::CrouchWalk,
        CharacterMoveState::Slide => HumanoidAnimState::Slide,
        CharacterMoveState::Jump => HumanoidAnimState::JumpRise,
        CharacterMoveState::DoubleJump => HumanoidAnimState::DoubleJumpFlip,
        CharacterMoveState::Fall => HumanoidAnimState::AirFall,
        CharacterMoveState::WallSlide => HumanoidAnimState::WallSlide,
        CharacterMoveState::Mantle => HumanoidAnimState::Mantle,
        CharacterMoveState::LandingRecovery => HumanoidAnimState::HardLanding,
        CharacterMoveState::Roll => HumanoidAnimState::TacticalRoll,
        CharacterMoveState::Dash => HumanoidAnimState::Dash,
        CharacterMoveState::Stagger => HumanoidAnimState::Stagger,
        CharacterMoveState::Swim => HumanoidAnimState::Swim,
        CharacterMoveState::Dead => HumanoidAnimState::RagdollCollapse,
    }
}

#[inline]
fn angle_delta(a: f32, b: f32) -> f32 {
    let mut d = (b - a) % std::f32::consts::TAU;
    if d > std::f32::consts::PI {
        d -= std::f32::consts::TAU;
    } else if d < -std::f32::consts::PI {
        d += std::f32::consts::TAU;
    }
    d
}

fn draw_rigged_humanoid(
    canvas: &mut Canvas,
    skeleton: &Skeleton,
    attachments: &[BoneAttachment],
    g: &SharedGame,
    override_color: Option<Color>,
    emissive_flash: Color,
    bone_debug: bool,
    debug_color: Color,
) {
    for att in attachments {
        let Some(&bone_m) = skeleton.world_matrices.get(att.bone_idx) else {
            continue;
        };
        let local_m = Mat4::from_trs(att.local_offset, att.local_rot, att.scale);
        let world_m = bone_m * local_m;
        let mesh = match att.mesh_kind {
            LimbMeshKind::Cube => &g.mesh_cube,
            LimbMeshKind::Sphere => &g.mesh_sphere,
            LimbMeshKind::Capsule => &g.mesh_capsule,
            LimbMeshKind::Cylinder => &g.mesh_cylinder,
            LimbMeshKind::Pyramid => &g.mesh_pyramid,
            LimbMeshKind::Torus => &g.mesh_torus,
        };
        let is_emissive = att.emissive != Color::BLACK;
        let mut mat = if is_emissive {
            Material3D::emissive(att.emissive)
        } else {
            let mut m = Material3D::solid(override_color.unwrap_or(att.color));
            m.specular = att.specular;
            m
        };
        if emissive_flash != Color::BLACK {
            mat.emissive = emissive_flash;
        }
        canvas.draw_mesh_3d(mesh, &world_m, &mat);
    }

    if bone_debug {
        draw_skeleton_debug(canvas, skeleton, debug_color);
    }
}

struct World3DNode {
    name: String,
    game: Rc<RefCell<SharedGame>>,
}

impl World3DNode {
    fn new(name: &str, game: Rc<RefCell<SharedGame>>) -> Self {
        Self {
            name: name.to_string(),
            game,
        }
    }

    fn step_simulation(&self, ctx: &mut NodeContext, dt: f32) {
        let mut g_guard = self.game.borrow_mut();
        let g = &mut *g_guard;

        // Global shortcuts
        if ctx.input.is_key_just_pressed(Key::Tab) || ctx.input.is_key_just_pressed(Key::Escape) {
            g.menu_open = !g.menu_open;
        }
        if ctx.input.is_key_just_pressed(Key::F2) {
            let next = (g.res_index + 1) % RES_PRESETS.len();
            g.apply_resolution_index(next);
        }
        if ctx.input.is_key_just_pressed(Key::F3) {
            g.water_enabled = !g.water_enabled;
            let state_str = if g.water_enabled { "ON" } else { "OFF" };
            g.set_toast(&format!("Water Physics: {}", state_str), 2.0, Color::CYAN);
        }
        if ctx.input.is_key_just_pressed(Key::F4) {
            g.bone_debug = !g.bone_debug;
            let state_str = if g.bone_debug { "ON" } else { "OFF" };
            g.set_toast(&format!("Bone Rig Debug: {}", state_str), 2.0, Color::YELLOW);
        }
        if ctx.input.is_key_just_pressed(Key::KeyV) {
            g.cam_mode = match g.cam_mode {
                CameraViewMode::ThirdPerson => CameraViewMode::FirstPerson,
                CameraViewMode::FirstPerson => CameraViewMode::ThirdPerson,
            };
        }
        if ctx.input.is_key_just_pressed(Key::KeyG) {
            g.fog_enabled = !g.fog_enabled;
        }
        if (g.phase == GamePhase::GameOver || g.phase == GamePhase::Victory || g.menu_open)
            && ctx.input.is_key_just_pressed(Key::KeyR)
        {
            g.reset_world();
            return;
        }

        // Settings Menu interaction
        if g.menu_open {
            let num_keys = [
                Key::Num1,
                Key::Num2,
                Key::Num3,
                Key::Num4,
                Key::Num5,
                Key::Num6,
            ];
            for (idx, k) in num_keys.iter().enumerate() {
                if ctx.input.is_key_just_pressed(*k) {
                    g.apply_resolution_index(idx);
                }
            }
            if ctx.input.is_mouse_button_just_pressed(MouseButton::Left) {
                let mpos = ctx.input.get_mouse_position();
                let buttons = g.ui_buttons.clone();
                for (rect, action) in buttons {
                    if rect.contains_point(mpos) {
                        match action {
                            UiAction::SetRes(i) => g.apply_resolution_index(i),
                            UiAction::ToggleWater => g.water_enabled = !g.water_enabled,
                            UiAction::ToggleBones => g.bone_debug = !g.bone_debug,
                            UiAction::ToggleCamera => {
                                g.cam_mode = match g.cam_mode {
                                    CameraViewMode::ThirdPerson => CameraViewMode::FirstPerson,
                                    CameraViewMode::FirstPerson => CameraViewMode::ThirdPerson,
                                };
                            }
                            UiAction::ToggleFog => g.fog_enabled = !g.fog_enabled,
                            UiAction::Resume => g.menu_open = false,
                            UiAction::Restart => {
                                g.reset_world();
                                return;
                            }
                        }
                        break;
                    }
                }
            }
            return;
        }

        let total_t = ctx.time.total_time();
        g.sounds.clear();
        if g.toast_timer > 0.0 {
            g.toast_timer = (g.toast_timer - dt).max(0.0);
        }
        g.cam_shake = (g.cam_shake - dt * 1.4).max(0.0);

        // 1. Update Moving Platforms
        for p in &mut g.platforms {
            p.prev_pos = p.pos;
            let s = (total_t * p.speed + p.phase).sin();
            p.pos = p.origin + p.amplitude * s;
        }

        // 2. Step RigidBody3D Dynamic Crates (+ flagged water buoyancy when water_enabled)
        let static_only = g.collect_solid_colliders(false);
        {
            let mut active_bodies: Vec<RigidBody3D> = Vec::new();
            let mut map_idx: Vec<usize> = Vec::new();
            for (idx, c) in g.crates.iter_mut().enumerate() {
                if c.flash_timer > 0.0 {
                    c.flash_timer = (c.flash_timer - dt).max(0.0);
                }
                if c.alive {
                    map_idx.push(idx);
                    active_bodies.push(c.body.clone());
                }
            }

            // Optional water buoyancy on crates only when water_enabled flag is true
            let mut crate_splashes = Vec::new();
            if g.water_enabled {
                for (ai, b) in active_bodies.iter_mut().enumerate() {
                    let buoy = g.lagoon.evaluate_buoyancy(
                        b.position,
                        b.velocity,
                        b.half_extents.y * 2.0,
                        520.0,
                        24.0,
                        total_t,
                    );
                    let orig_i = map_idx[ai];
                    if let Some(sp_i) = WaterVolume3D::check_splash(
                        g.crates[orig_i].was_submerged,
                        buoy.is_submerged,
                        b.velocity.y,
                    ) {
                        crate_splashes.push((b.position, sp_i));
                    }
                    g.crates[orig_i].was_submerged = buoy.is_submerged;
                    if buoy.is_submerged {
                        b.wake();
                        b.velocity += buoy.acceleration * dt;
                    }
                }
            }

            step_rigid_bodies_3d(&mut active_bodies, &static_only, dt, 24.0);

            for (ai, b) in active_bodies.into_iter().enumerate() {
                let orig_i = map_idx[ai];
                g.crates[orig_i].body = b;
            }
            for (sp_pos, sp_int) in crate_splashes {
                g.spawn_water_splash(sp_pos, sp_int, total_t);
            }
        }

        // Update pickups, particles, shockwaves
        for pk in &mut g.pickups {
            if !pk.collected {
                pk.spin += dt * 2.4;
                pk.pos = pk.base_pos + Vec3::new(0.0, (total_t * 3.0 + pk.base_pos.x).sin() * 0.18, 0.0);
            }
        }
        for part in &mut g.particles {
            part.vel.y -= part.gravity * dt;
            part.pos += part.vel * dt;
            part.life -= dt;
        }
        g.particles.retain(|p| p.life > 0.0);
        for sw in &mut g.shockwaves {
            sw.life -= dt;
            let t = 1.0 - (sw.life / sw.max_life).clamp(0.0, 1.0);
            sw.radius = sw.max_radius * t;
        }
        g.shockwaves.retain(|sw| sw.life > 0.0);

        if g.phase == GamePhase::GameOver || g.phase == GamePhase::Victory {
            // Keep updating player death ragdoll collapse pose smoothly
            let p_params = HumanoidAnimParams {
                state: HumanoidAnimState::RagdollCollapse,
                ..Default::default()
            };
            let pos = g.player_motor.position;
            let yaw = g.player_motor.yaw;
            g.player_animator.update(&mut g.player_skeleton, &p_params, dt);
            g.player_skeleton.compute_world_matrices(Mat4::from_trs(pos, Vec3::new(0.0, yaw, 0.0), Vec3::ONE));
            return;
        }

        // Player Timers
        g.invuln_timer = (g.invuln_timer - dt).max(0.0);
        g.hurt_flash = (g.hurt_flash - dt).max(0.0);
        g.fire_cd = (g.fire_cd - dt).max(0.0);
        g.pulse_cd = (g.pulse_cd - dt).max(0.0);
        g.melee_cd = (g.melee_cd - dt).max(0.0);
        g.player_recoil = (g.player_recoil - dt * 5.0).max(0.0);
        g.player_melee_timer = (g.player_melee_timer - dt).max(0.0);
        g.player_pulse_anim = (g.player_pulse_anim - dt).max(0.0);
        g.swim_ripple_cd = (g.swim_ripple_cd - dt).max(0.0);
        if g.combo_timer > 0.0 {
            g.combo_timer -= dt;
            if g.combo_timer <= 0.0 {
                g.combo = 1;
            }
        }
        g.stamina = (g.stamina + 22.0 * dt).min(g.max_stamina);

        // Camera Look (Mouse delta + Arrow keys)
        let mouse_delta = ctx.input.get_mouse_delta();
        g.cam_yaw -= mouse_delta.x * 0.0045;
        g.cam_pitch = (g.cam_pitch + mouse_delta.y * 0.0035).clamp(-0.42, 1.15);

        let yaw_keys = (if ctx.input.is_key_pressed(Key::Left) { 1.0 } else { 0.0 })
            - (if ctx.input.is_key_pressed(Key::Right) { 1.0 } else { 0.0 });
        g.cam_yaw += yaw_keys * 2.4 * dt;
        let pitch_keys = (if ctx.input.is_key_pressed(Key::Up) { -1.0 } else { 0.0 })
            + (if ctx.input.is_key_pressed(Key::Down) { 1.0 } else { 0.0 });
        g.cam_pitch = (g.cam_pitch + pitch_keys * 1.45 * dt).clamp(-0.42, 1.15);

        let forward_xz = Vec3::new(-g.cam_yaw.sin(), 0.0, -g.cam_yaw.cos()).normalized();
        let right_xz = Vec3::new(g.cam_yaw.cos(), 0.0, -g.cam_yaw.sin()).normalized();

        let move_fwd = (if ctx.input.is_key_pressed(Key::KeyW) { 1.0 } else { 0.0 })
            - (if ctx.input.is_key_pressed(Key::KeyS) { 1.0 } else { 0.0 });
        let move_right = (if ctx.input.is_key_pressed(Key::KeyD) { 1.0 } else { 0.0 })
            - (if ctx.input.is_key_pressed(Key::KeyA) { 1.0 } else { 0.0 });

        let wish_dir = forward_xz * move_fwd + right_xz * move_right;
        let wish_dir = if wish_dir.length_squared() > 1e-4 {
            wish_dir.normalized()
        } else {
            Vec3::ZERO
        };

        // Moving platform carry
        let feet_y = g.player_motor.feet_y();
        for p in &g.platforms {
            let top_y = p.pos.y + p.half_extents.y;
            if (feet_y - top_y).abs() < 0.28
                && (g.player_motor.position.x - p.pos.x).abs() <= p.half_extents.x + 0.35
                && (g.player_motor.position.z - p.pos.z).abs() <= p.half_extents.z + 0.35
            {
                g.player_motor.position += p.pos - p.prev_pos;
                break;
            }
        }

        // Player pushes dynamic crates smoothly on horizontal bump
        let p_pos_pre = g.player_motor.position;
        let p_shape = g.player_motor.current_shape();
        for c in &mut g.crates {
            if !c.alive {
                continue;
            }
            if let Some(col) = check_collision_3d(p_pos_pre, &p_shape, c.body.position, &c.body.shape()) {
                if col.normal.y.abs() < 0.45 && g.player_motor.velocity.xz_length() > 0.3 {
                    let push_dir = Vec3::new(-col.normal.x, 0.0, -col.normal.z).normalized();
                    c.body.apply_impulse(push_dir * (18.0 * dt), p_pos_pre);
                }
            }
        }

        let colliders = g.collect_solid_colliders(true);

        // Optional Water physics when --water / F3 is active
        let mut player_in_water_now = false;
        if g.water_enabled {
            let p_buoy = g.lagoon.evaluate_buoyancy(
                g.player_motor.position,
                g.player_motor.velocity,
                g.player_motor.current_height,
                930.0,
                24.0,
                total_t,
            );
            if let Some(sp_int) = WaterVolume3D::check_splash(
                g.player_in_water,
                p_buoy.is_submerged,
                g.player_motor.velocity.y,
            ) {
                let ppos = g.player_motor.position;
                g.spawn_water_splash(ppos, sp_int, total_t);
            }
            g.player_in_water = p_buoy.is_submerged;
            g.player_head_underwater = p_buoy.head_underwater;
            player_in_water_now = p_buoy.is_submerged;

            if p_buoy.head_underwater {
                g.oxygen = (g.oxygen - 7.5 * dt).max(0.0);
                if g.oxygen <= 0.0 {
                    g.damage_player(9.0 * dt, Vec3::ZERO, true);
                }
            } else {
                g.oxygen = (g.oxygen + 32.0 * dt).min(g.max_oxygen);
            }

            if p_buoy.is_submerged {
                let swim_accel = 16.5;
                g.player_motor.velocity.x += wish_dir.x * swim_accel * dt;
                g.player_motor.velocity.z += wish_dir.z * swim_accel * dt;
                if ctx.input.is_key_pressed(Key::Space) {
                    if p_buoy.submerged_fraction < 0.45 && g.player_motor.velocity.y >= -1.0 {
                        g.player_motor.velocity.y = 8.6;
                    } else {
                        g.player_motor.velocity.y += 18.0 * dt;
                    }
                } else if ctx.input.is_key_pressed(Key::LeftControl) {
                    g.player_motor.velocity.y -= 15.0 * dt;
                }
                g.player_motor.velocity += p_buoy.acceleration * dt;
            }
        } else {
            g.player_in_water = false;
            g.player_head_underwater = false;
            g.oxygen = g.max_oxygen;
        }

        // Player CharacterMotor3D Step
        let want_sprint = (ctx.input.is_key_pressed(Key::LeftShift)
            || ctx.input.is_key_pressed(Key::RightShift))
            && g.stamina > 6.0
            && wish_dir.length_squared() > 1e-4;
        if want_sprint && g.player_motor.is_on_floor {
            g.stamina = (g.stamina - 10.0 * dt).max(0.0);
            g.emit_sound(g.player_motor.position, 6.5, Team::Player, 0.35);
        }

        let want_dash = ctx.input.is_key_just_pressed(Key::KeyQ) && g.stamina >= 25.0;
        if want_dash {
            g.stamina -= 25.0;
            g.invuln_timer = g.invuln_timer.max(0.24);
            let ppos = g.player_motor.position;
            g.spawn_burst(ppos, 10, Color::CYAN, 3.8, 0.20);
        }

        let ctrl_pressed = ctx.input.is_key_pressed(Key::LeftControl)
            || ctx.input.is_key_pressed(Key::RightControl);
        let ctrl_just = ctx.input.is_key_just_pressed(Key::LeftControl)
            || ctx.input.is_key_just_pressed(Key::RightControl);

        let motor_input = MotorInput {
            wish_dir,
            sprint: want_sprint,
            crouch: ctrl_pressed && !player_in_water_now,
            jump_pressed: ctx.input.is_key_just_pressed(Key::Space) && !player_in_water_now,
            jump_held: ctx.input.is_key_pressed(Key::Space),
            dash_pressed: want_dash,
            roll_pressed: ctrl_just && !player_in_water_now,
            facing_yaw: if g.cam_mode == CameraViewMode::FirstPerson
                || ctx.input.is_mouse_button_pressed(MouseButton::Left)
                || ctx.input.is_key_pressed(Key::KeyF)
            {
                g.cam_yaw
            } else {
                g.player_motor.yaw
            },
        };

        let prev_motor_state = g.player_motor.state;
        if let Some(land) = g.player_motor.step(&motor_input, dt, &colliders) {
            if land.noise_radius > 1.0 {
                g.emit_sound(g.player_motor.position, land.noise_radius, Team::Player, 0.9);
            }
            match land.tier {
                FallTier::Soft => {
                    g.player_squash_pending = 0.14;
                }
                FallTier::Medium => {
                    g.player_squash_pending = 0.24;
                    if land.roll_saved {
                        g.set_toast("TACTICAL ROLL - FALL NEGATED", 2.0, Color::rgb(85, 235, 145));
                        let pp = g.player_motor.position;
                        g.spawn_burst(pp, 10, Color::rgb(120, 235, 175), 3.6, 0.18);
                    } else if land.damage >= 1.0 {
                        let dmg = land.damage.round();
                        g.damage_player(land.damage, Vec3::ZERO, true);
                        g.set_toast(&format!("MEDIUM FALL  -{} HP", dmg as i32), 2.0, Color::YELLOW);
                    }
                }
                FallTier::Hard | FallTier::Extreme => {
                    g.player_squash_pending = 0.34;
                    if land.roll_saved {
                        let dmg = land.damage.round() as i32;
                        if dmg > 0 {
                            g.damage_player(land.damage, Vec3::ZERO, true);
                        }
                        g.set_toast(
                            &format!("TACTICAL ROLL SAVED! (-{} HP)", dmg),
                            2.4,
                            Color::rgb(85, 235, 145),
                        );
                    } else {
                        let dmg = land.damage.round() as i32;
                        g.damage_player(land.damage, Vec3::ZERO, true);
                        g.set_toast(&format!("HEAVY IMPACT  -{} HP", dmg), 2.4, Color::rgb(255, 92, 92));
                    }
                    let pp = g.player_motor.position - Vec3::new(0.0, 0.75, 0.0);
                    g.spawn_burst(pp, 14, Color::rgb(215, 200, 175), 4.8, 0.22);
                }
                FallTier::None => {}
            }
        }
        if prev_motor_state != CharacterMoveState::Mantle
            && g.player_motor.state == CharacterMoveState::Mantle
        {
            g.set_toast("LEDGE MANTLE", 1.2, Color::rgb(120, 210, 255));
        }
        if prev_motor_state != CharacterMoveState::WallSlide
            && g.player_motor.state == CharacterMoveState::WallSlide
        {
            g.set_toast("WALL SLIDE (SPACE TO WALL-JUMP)", 1.3, Color::rgb(175, 225, 255));
        }

        // Fall into East Lava Chasm reset
        if g.player_motor.position.y < -1.55
            && !g.lagoon.contains_xz(g.player_motor.position.x, g.player_motor.position.z)
        {
            let respawn = Vec3::new(0.0, 1.35, 12.0);
            g.player_motor.reset(respawn);
            g.damage_player(20.0, Vec3::UP * 3.0, true);
            g.set_toast("LAVA HAZARD -20 HP", 2.0, Color::rgb(255, 110, 60));
        }

        // Update Camera State
        let look_dir = Vec3::new(
            -g.cam_yaw.sin() * g.cam_pitch.cos(),
            -g.cam_pitch.sin(),
            -g.cam_yaw.cos() * g.cam_pitch.cos(),
        )
        .normalized();
        let shake_off = if g.cam_shake > 0.0 {
            Vec3::new(
                (total_t * 47.0).sin() * g.cam_shake,
                (total_t * 61.0).cos() * g.cam_shake,
                0.0,
            )
        } else {
            Vec3::ZERO
        };

        match g.cam_mode {
            CameraViewMode::ThirdPerson => {
                let eye_h = if g.player_motor.is_crouching { 0.55 } else { 0.95 };
                let focus = g.player_motor.position + Vec3::new(0.0, eye_h, 0.0);
                let desired_cam = focus - look_dir * g.cam_dist;
                let ray_back = Ray3D::new(focus, (desired_cam - focus).normalized());
                let dist = if let Some((_, hit_d, _)) =
                    raycast_colliders_3d(ray_back, g.cam_dist, &colliders)
                {
                    (hit_d - 0.35).max(1.2)
                } else {
                    g.cam_dist
                };
                g.cam_pos = focus + ray_back.direction * dist + shake_off;
                g.cam_look = focus + look_dir * 8.0 + shake_off * 0.5;
            }
            CameraViewMode::FirstPerson => {
                let eye_h = if g.player_motor.is_crouching { 0.25 } else { 0.62 };
                g.cam_pos = g.player_motor.position + Vec3::new(0.0, eye_h, 0.0) + shake_off;
                g.cam_look = g.cam_pos + look_dir * 12.0;
            }
        }

        // Friendly Scout proximity & [E] Interact / Quick Melee
        let ppos = g.player_motor.position;
        g.near_ally = false;
        for n in &g.npcs {
            if n.brain.team == Team::Friendly && n.alive && n.motor.position.distance_to(ppos) < 3.4 {
                g.near_ally = true;
                g.ally_name = n.name.to_string();
                break;
            }
        }

        if ctx.input.is_key_just_pressed(Key::KeyE) {
            if g.near_ally {
                let left = g.total_crystals.saturating_sub(g.crystals_collected);
                let lines = [
                    format!("Kael: Collect {} more Chrono Crystal(s) to unlock North Sanctum.", left),
                    "Kael: Climb SE Parkour Spire & press [Ctrl] right before landing for a Tactical Roll!".to_string(),
                    "Kael: Press [F3] to test Water Buoyancy or [F4] to inspect live 15-bone rigs!".to_string(),
                ];
                let msg = lines[g.dialogue_idx % lines.len()].clone();
                g.dialogue_idx += 1;
                g.set_toast(&msg, 4.2, Color::rgb(130, 255, 220));
            } else if g.melee_cd <= 0.0 && g.stamina >= 12.0 {
                g.melee_cd = 0.52;
                g.player_melee_timer = 0.26;
                g.stamina -= 12.0;
                g.emit_sound(ppos, 8.0, Team::Player, 0.75);
                let slash_pos = ppos + forward_xz * 1.3;
                g.spawn_burst(slash_pos, 8, Color::CYAN, 4.5, 0.20);
                for idx in 0..g.npcs.len() {
                    if g.npcs[idx].alive
                        && g.npcs[idx].active
                        && g.npcs[idx].brain.team == Team::Hostile
                        && g.npcs[idx].motor.position.distance_to(slash_pos) < 2.3
                    {
                        let push = (g.npcs[idx].motor.position - ppos).normalized() * 8.5 + Vec3::UP * 3.2;
                        g.damage_npc(idx, 34.0, push);
                    }
                }
                for c in &mut g.crates {
                    if c.alive && c.body.position.distance_to(slash_pos) < 2.0 {
                        c.body.apply_impulse(forward_xz * 75.0 + Vec3::UP * 25.0, slash_pos);
                        c.flash_timer = 0.14;
                    }
                }
            }
        }

        // Fire Plasma Bolt
        let firing = ctx.input.is_mouse_button_pressed(MouseButton::Left)
            || ctx.input.is_key_pressed(Key::KeyF)
            || ctx.input.is_key_pressed(Key::KeyJ);
        if firing && g.fire_cd <= 0.0 {
            g.fire_cd = 0.22;
            g.player_recoil = 1.0;
            g.emit_sound(ppos, 14.0, Team::Player, 1.0);
            let muzzle = match g.cam_mode {
                CameraViewMode::FirstPerson => g.cam_pos + look_dir * 0.7,
                CameraViewMode::ThirdPerson => ppos + Vec3::new(0.0, 0.42, 0.0) + look_dir * 0.85,
            };
            let aim_target = if let Some((_, hit_d, _)) =
                raycast_colliders_3d(Ray3D::new(g.cam_pos, look_dir), 55.0, &colliders)
            {
                g.cam_pos + look_dir * hit_d
            } else {
                g.cam_pos + look_dir * 45.0
            };
            let shot_dir = (aim_target - muzzle).normalized();
            g.projectiles.push(Projectile {
                pos: muzzle,
                vel: shot_dir * 30.0,
                owner_team: Team::Player,
                radius: 0.22,
                damage: 25.0,
                life: 1.8,
                color: Color::CYAN,
                was_submerged: g.water_enabled
                    && g.lagoon.contains_xz(muzzle.x, muzzle.z)
                    && muzzle.y < g.lagoon.base_surface_y(),
            });
        }

        // Chrono Pulse AoE (blasts enemies + rigid body crates!)
        if (ctx.input.is_mouse_button_just_pressed(MouseButton::Right)
            || ctx.input.is_key_just_pressed(Key::KeyC)
            || ctx.input.is_key_just_pressed(Key::KeyK))
            && g.pulse_cd <= 0.0
            && g.stamina >= 20.0
        {
            g.stamina -= 20.0;
            g.pulse_cd = g.pulse_max_cd;
            g.player_pulse_anim = 0.40;
            g.emit_sound(ppos, 18.0, Team::Player, 1.0);
            g.shockwaves.push(ShockwaveRing {
                center: ppos - Vec3::new(0.0, 0.25, 0.0),
                radius: 0.4,
                max_radius: 6.2,
                life: 0.42,
                max_life: 0.42,
                color: Color::CYAN,
            });
            g.spawn_burst(ppos, 16, Color::CYAN, 6.2, 0.24);
            if g.water_enabled
                && (g.lagoon.contains_xz(ppos.x, ppos.z) || ppos.distance_to(g.lagoon.center) < 9.0)
            {
                g.lagoon.add_ripple(ppos.x, ppos.z, total_t, 0.28);
            }
            for proj in &mut g.projectiles {
                if proj.owner_team == Team::Hostile && proj.pos.distance_to(ppos) < 6.4 {
                    proj.life = 0.0;
                }
            }
            for c in &mut g.crates {
                if c.alive {
                    c.body.apply_explosion(ppos, 6.8, 120.0, 55.0);
                    if c.body.position.distance_to(ppos) < 6.2 {
                        c.hp -= 24.0;
                        c.flash_timer = 0.14;
                    }
                }
            }
            for idx in 0..g.npcs.len() {
                if g.npcs[idx].alive
                    && g.npcs[idx].active
                    && g.npcs[idx].brain.team == Team::Hostile
                    && g.npcs[idx].motor.position.distance_to(ppos) < 6.2
                {
                    let push = (g.npcs[idx].motor.position - ppos).normalized() * 10.5 + Vec3::UP * 4.5;
                    g.damage_npc(idx, 36.0, push);
                }
            }
        }

        // Update Player 15-bone Skeleton & Procedural Animator
        {
            let anim_state = move_state_to_anim_state(g.player_motor.state, g.player_in_water);
            let turn_rate = angle_delta(g.player_prev_yaw, g.player_motor.yaw) / dt.max(0.001);
            g.player_prev_yaw = g.player_motor.yaw;
            let upper_action = if g.player_pulse_anim > 0.0 {
                UpperBodyAction::PulseCast {
                    progress: 1.0 - (g.player_pulse_anim / 0.40).clamp(0.0, 1.0),
                }
            } else if g.player_melee_timer > 0.0 {
                UpperBodyAction::MeleeSlash {
                    progress: 1.0 - (g.player_melee_timer / 0.26).clamp(0.0, 1.0),
                }
            } else if firing || g.player_recoil > 0.05 || g.cam_mode == CameraViewMode::FirstPerson {
                UpperBodyAction::AimRifle {
                    pitch: -g.cam_pitch * 0.85,
                    recoil: g.player_recoil,
                }
            } else {
                UpperBodyAction::None
            };
            let params = HumanoidAnimParams {
                state: anim_state,
                speed_xz: g.player_motor.velocity.xz_length(),
                velocity_y: g.player_motor.velocity.y,
                turn_rate,
                upper_action,
                landing_squash: g.player_squash_pending,
            };
            g.player_squash_pending = 0.0;
            g.player_animator.update(&mut g.player_skeleton, &params, dt);
            let root_m = Mat4::from_trs(
                g.player_motor.position,
                Vec3::new(0.0, g.player_motor.yaw, 0.0),
                Vec3::ONE,
            );
            g.player_skeleton.compute_world_matrices(root_m);
        }

        // Collect Pickups
        let mut crystal_gained = false;
        let mut collected_bursts = Vec::new();
        for pk in &mut g.pickups {
            if !pk.collected && pk.pos.distance_to(ppos) < 1.55 {
                pk.collected = true;
                match pk.kind {
                    PickupKind::ChronoCrystal => {
                        g.crystals_collected += 1;
                        g.score += 350;
                        crystal_gained = true;
                        collected_bursts.push((pk.pos, Color::CYAN));
                    }
                    PickupKind::HealthOrb => {
                        g.hp = (g.hp + 30.0).min(g.max_hp);
                        g.score += 50;
                        collected_bursts.push((pk.pos, Color::GREEN));
                    }
                    PickupKind::EnergyOrb => {
                        g.stamina = (g.stamina + 45.0).min(g.max_stamina);
                        g.score += 50;
                        collected_bursts.push((pk.pos, Color::YELLOW));
                    }
                }
            }
        }
        for (bp, bc) in collected_bursts {
            g.spawn_burst(bp, 16, bc, 5.5, 0.26);
        }
        if crystal_gained {
            g.set_toast(
                &format!("CHRONO CRYSTAL {}/{}", g.crystals_collected, g.total_crystals),
                2.2,
                Color::CYAN,
            );
        }
        if crystal_gained && g.crystals_collected >= g.total_crystals && g.gate_active {
            g.gate_active = false;
            g.phase = GamePhase::DefeatBoss;
            let gp = g.gate_pos;
            g.spawn_burst(gp, 24, Color::CYAN, 6.5, 0.32);
            g.set_toast("NORTH SANCTUM UNLOCKED!", 3.2, Color::rgb(130, 245, 255));
            for n in &mut g.npcs {
                if n.brain.role == NpcRole::Boss {
                    n.active = true;
                }
            }
        }

        // Update Projectiles
        let mut crate_drops = Vec::new();
        let mut npc_hits: Vec<(usize, f32, Vec3)> = Vec::new();
        let mut player_hit: Option<(f32, Vec3)> = None;
        let mut impact_bursts = Vec::new();
        let mut water_impacts = Vec::new();

        for proj in &mut g.projectiles {
            if proj.life <= 0.0 {
                continue;
            }
            proj.life -= dt;
            if g.water_enabled {
                let in_water = g.lagoon.contains_xz(proj.pos.x, proj.pos.z)
                    && proj.pos.y < g.lagoon.surface_height(proj.pos.x, proj.pos.z, total_t);
                if !proj.was_submerged && in_water {
                    water_impacts.push(proj.pos);
                    proj.vel *= 0.62;
                }
                proj.was_submerged = in_water;
                if in_water {
                    proj.vel *= (1.0 - 2.2 * dt).max(0.2);
                }
            }

            let step = proj.vel * dt;
            let step_len = step.length();
            if step_len > 1e-5 {
                let ray = Ray3D::new(proj.pos, step / step_len);
                if let Some((_, hit_t, _)) =
                    raycast_colliders_3d(ray, step_len + proj.radius, &colliders)
                {
                    let hit_pt = ray.point_at(hit_t);
                    impact_bursts.push((hit_pt, proj.color));
                    let impulse = (proj.vel.normalized()) * 42.0 + Vec3::UP * 10.0;
                    for c in &mut g.crates {
                        if c.alive && c.body.position.distance_to(hit_pt) < 1.35 {
                            c.body.apply_impulse(impulse, hit_pt);
                            c.hp -= proj.damage;
                            c.flash_timer = 0.14;
                            if c.hp <= 0.0 {
                                c.alive = false;
                                crate_drops.push(c.body.position);
                            }
                            break;
                        }
                    }
                    proj.life = 0.0;
                    continue;
                }
            }

            proj.pos += step;

            match proj.owner_team {
                Team::Player | Team::Friendly => {
                    for (idx, n) in g.npcs.iter().enumerate() {
                        if !n.alive || !n.active || n.brain.team != Team::Hostile {
                            continue;
                        }
                        if proj.pos.distance_to(n.motor.position) <= n.motor.config.radius * 1.45 + proj.radius {
                            let knock = proj.vel.normalized() * 3.8 + Vec3::UP * 1.2;
                            npc_hits.push((idx, proj.damage, knock));
                            impact_bursts.push((proj.pos, proj.color));
                            proj.life = 0.0;
                            break;
                        }
                    }
                }
                Team::Hostile => {
                    if proj.pos.distance_to(ppos) <= g.player_motor.config.radius + proj.radius + 0.15 {
                        let knock = Vec3::new(proj.vel.x, 0.0, proj.vel.z).normalized() * 6.5 + Vec3::UP * 2.5;
                        player_hit = Some((proj.damage, knock));
                        impact_bursts.push((proj.pos, proj.color));
                        proj.life = 0.0;
                    }
                }
            }
        }
        g.projectiles.retain(|p| p.life > 0.0);

        for wp in water_impacts {
            g.spawn_water_splash(wp, 0.65, total_t);
        }
        for (hp_pt, hc) in impact_bursts {
            g.spawn_burst(hp_pt, 6, hc, 3.2, 0.16);
        }
        for (i, dp) in crate_drops.into_iter().enumerate() {
            g.spawn_burst(dp, 12, Color::rgb(190, 130, 70), 5.0, 0.25);
            g.pickups.push(Pickup {
                base_pos: dp,
                pos: dp,
                kind: if i % 2 == 0 { PickupKind::HealthOrb } else { PickupKind::EnergyOrb },
                collected: false,
                spin: 0.0,
            });
        }
        for (idx, dmg, knock) in npc_hits {
            g.damage_npc(idx, dmg, knock);
        }
        if let Some((dmg, knock)) = player_hit {
            g.damage_player(dmg, knock, false);
        }

        // Update All 15-Bone Rigged NPCs (Tactical AI Brain + CharacterMotor3D + Ragdoll)
        let sounds_snapshot = g.sounds.clone();
        let hostile_positions: Vec<Vec3> = g
            .npcs
            .iter()
            .filter(|n| n.alive && n.active && n.brain.team == Team::Hostile)
            .map(|n| n.motor.position)
            .collect();

        let mut callouts: Vec<(Vec3, f32)> = Vec::new();
        let mut spawned_projs: Vec<Projectile> = Vec::new();
        let mut slam_events: Vec<(Vec3, f32, Color)> = Vec::new();
        let mut melee_player_hits: Vec<(f32, Vec3)> = Vec::new();
        let mut npc_fall_kills: Vec<usize> = Vec::new();
        let mut boss_summon_spots: Vec<Vec3> = Vec::new();

        for idx in 0..g.npcs.len() {
            let n = &mut g.npcs[idx];
            if !n.alive {
                n.death_timer -= dt;
                // Keep landing corpse safely on floor + animate ragdoll collapse
                let _ = n.motor.step(&MotorInput::default(), dt, &colliders);
                let anim = HumanoidAnimParams {
                    state: HumanoidAnimState::RagdollCollapse,
                    ..Default::default()
                };
                n.animator.update(&mut n.skeleton, &anim, dt);
                n.skeleton.compute_world_matrices(Mat4::from_trs(
                    n.motor.position,
                    Vec3::new(0.0, n.motor.yaw, 0.0),
                    Vec3::ONE,
                ));
                continue;
            }
            if !n.active {
                n.skeleton.compute_world_matrices(Mat4::from_trs(
                    n.motor.position,
                    Vec3::new(0.0, n.motor.yaw, 0.0),
                    Vec3::ONE,
                ));
                continue;
            }

            n.hit_flash = (n.hit_flash - dt).max(0.0);
            n.recoil = (n.recoil - dt * 5.0).max(0.0);

            // Pick target: Hostiles target Player; Friendly Scout targets nearest active Alert/nearby Hostile
            let target = match n.brain.team {
                Team::Hostile => Some((ppos, g.player_motor.is_crouching)),
                Team::Friendly => hostile_positions
                    .iter()
                    .copied()
                    .min_by(|a, b| a.distance_to(n.motor.position).total_cmp(&b.distance_to(n.motor.position)))
                    .map(|pos| (pos, false)),
                Team::Player => None,
            };

            let focus_look = if n.brain.team == Team::Friendly {
                Some(ppos + Vec3::new(0.0, 0.45, 0.0))
            } else {
                None
            };

            // Other allies for boids separation (zero heap alloc: evaluate filters dist <= 0.05)
            let allies: &[Vec3] = if n.brain.team == Team::Hostile {
                &hostile_positions
            } else {
                &[]
            };

            let hp_ratio = (n.hp / n.max_hp.max(1.0)).clamp(0.0, 1.0);
            let dec = n.brain.evaluate(
                n.motor.position,
                n.motor.yaw,
                n.motor.is_on_floor,
                hp_ratio,
                target,
                focus_look,
                allies,
                &sounds_snapshot,
                &colliders,
                dt,
            );
            n.upper_action = dec.upper_action;

            if let Some(alert_pos) = dec.broadcast_alert {
                callouts.push((alert_pos, n.brain.perception.callout_radius));
            }

            // Boss phase-2 summon transition
            if n.brain.role == NpcRole::Boss && hp_ratio <= 0.5 && !n.phase_two {
                n.phase_two = true;
                slam_events.push((n.motor.position, 7.2, Color::MAGENTA));
                if !n.summoned_adds {
                    n.summoned_adds = true;
                    boss_summon_spots.push(n.motor.position + Vec3::new(-4.5, 0.8, 2.5));
                    boss_summon_spots.push(n.motor.position + Vec3::new(4.5, 0.8, 2.5));
                }
            }

            // Step NPC CharacterMotor3D & check NPC fall damage!
            if let Some(land) = n.motor.step(&dec.motor_input, dt, &colliders) {
                if land.damage >= 2.0 && n.brain.team == Team::Hostile {
                    n.hp -= land.damage;
                    n.hit_flash = 0.20;
                    if n.hp <= 0.0 {
                        npc_fall_kills.push(idx);
                    }
                }
            }

            // Clamp Boss inside North Sanctum
            if n.brain.role == NpcRole::Boss {
                n.motor.position.x = n.motor.position.x.clamp(-9.5, 9.5);
                n.motor.position.z = n.motor.position.z.clamp(-27.5, -14.8);
            }

            // Execute combat outputs
            if let Some(shot_dir) = dec.fire_projectile {
                n.recoil = 1.0;
                let eye = n.motor.position + Vec3::new(0.0, 0.55, 0.0);
                if n.brain.role == NpcRole::Boss {
                    let volley = if n.phase_two { 5 } else { 3 };
                    let base_yaw = (-shot_dir.x).atan2(-shot_dir.z);
                    for k in 0..volley {
                        let off = (k as f32 - (volley - 1) as f32 * 0.5) * 0.22;
                        let sy = base_yaw + off;
                        let vdir = Vec3::new(-sy.sin(), shot_dir.y.clamp(-0.25, 0.15), -sy.cos()).normalized();
                        spawned_projs.push(Projectile {
                            pos: eye + vdir * 1.1,
                            vel: vdir * if n.phase_two { 15.0 } else { 12.0 },
                            owner_team: Team::Hostile,
                            radius: 0.26,
                            damage: 14.0,
                            life: 2.6,
                            color: if n.phase_two { Color::MAGENTA } else { Color::rgb(255, 110, 40) },
                            was_submerged: false,
                        });
                    }
                } else {
                    let (col, dmg, spd) = match n.brain.team {
                        Team::Friendly => (Color::rgb(110, 255, 220), 20.0, 26.0),
                        _ => (Color::RED, 12.0, 15.5),
                    };
                    spawned_projs.push(Projectile {
                        pos: eye + shot_dir * 0.85,
                        vel: shot_dir * spd,
                        owner_team: n.brain.team,
                        radius: 0.22,
                        damage: dmg,
                        life: 2.4,
                        color: col,
                        was_submerged: false,
                    });
                }
            }

            if dec.melee_strike && n.motor.position.distance_to(ppos) <= 2.6 {
                let knock = Vec3::new(ppos.x - n.motor.position.x, 0.0, ppos.z - n.motor.position.z).normalized() * 7.5 + Vec3::UP * 3.0;
                melee_player_hits.push((14.0, knock));
            }

            if dec.ground_slam {
                let rad = if n.brain.role == NpcRole::Boss { 6.5 } else { 4.8 };
                let col = if n.brain.role == NpcRole::Boss { Color::MAGENTA } else { Color::rgb(255, 145, 50) };
                slam_events.push((n.motor.position - Vec3::new(0.0, 0.7, 0.0), rad, col));
                if n.motor.position.distance_to(ppos) <= rad {
                    let away = (ppos - n.motor.position).normalized();
                    melee_player_hits.push((
                        if n.brain.role == NpcRole::Boss { 22.0 } else { 18.0 },
                        Vec3::new(away.x, 0.0, away.z).normalized() * 10.5 + Vec3::UP * 5.2,
                    ));
                }
            }

            // Update 15-Bone Animator + Look-At + World Matrices
            let anim_state = move_state_to_anim_state(n.motor.state, false);
            let turn_rate = angle_delta(n.prev_yaw, n.motor.yaw) / dt.max(0.001);
            n.prev_yaw = n.motor.yaw;
            let anim_params = HumanoidAnimParams {
                state: anim_state,
                speed_xz: n.motor.velocity.xz_length(),
                velocity_y: n.motor.velocity.y,
                turn_rate,
                upper_action: n.upper_action,
                landing_squash: 0.0,
            };
            n.animator.update(&mut n.skeleton, &anim_params, dt);
            let root_m = Mat4::from_trs(
                n.motor.position,
                Vec3::new(0.0, n.motor.yaw, 0.0),
                Vec3::ONE,
            );
            n.skeleton.compute_world_matrices(root_m);
            if n.brain.role == NpcRole::FriendlyScout && n.motor.position.distance_to(ppos) < 12.0 {
                n.skeleton.apply_look_at(
                    humanoid_bones::HEAD,
                    root_m,
                    dec.look_target,
                    0.85,
                    0.45,
                    0.75,
                );
            }
        }

        // Remove long-dead ragdolls
        g.npcs.retain(|n| n.alive || n.death_timer > 0.0);

        for idx in npc_fall_kills {
            if idx < g.npcs.len() {
                g.damage_npc(idx, 1.0, Vec3::ZERO);
            }
        }
        for (alert_pos, call_r) in callouts {
            for n in &mut g.npcs {
                if n.alive
                    && n.active
                    && n.brain.team == Team::Hostile
                    && n.motor.position.distance_to(alert_pos) <= call_r + 12.0
                {
                    n.brain.receive_ally_callout(alert_pos);
                }
            }
        }
        g.projectiles.extend(spawned_projs);
        for (sc, sr, scol) in slam_events {
            g.shockwaves.push(ShockwaveRing {
                center: sc,
                radius: 0.5,
                max_radius: sr,
                life: 0.48,
                max_life: 0.48,
                color: scol,
            });
            g.spawn_burst(sc, 16, scol, 6.2, 0.26);
            for c in &mut g.crates {
                if c.alive {
                    c.body.apply_explosion(sc, sr + 1.5, 110.0, 55.0);
                }
            }
        }
        for (dmg, knock) in melee_player_hits {
            g.damage_player(dmg, knock, false);
        }
        for sp in boss_summon_spots {
            g.add_npc(
                "Sanctum Striker",
                NpcRole::Striker,
                Team::Hostile,
                sp,
                vec![sp, sp + Vec3::new(0.0, 0.0, 4.0)],
                55.0,
                0.96,
                Color::rgb(220, 62, 95),
                Color::rgb(42, 34, 40),
                Color::MAGENTA,
                false,
                true,
            );
        }

        g.rebuild_lagoon_mesh(total_t);
    }
}

impl Node for World3DNode {
    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
    }

    fn physics_process(&mut self, ctx: &mut NodeContext, delta: f32) {
        self.step_simulation(ctx, delta);
    }

    fn draw(&mut self, ctx: &mut NodeContext, canvas: &mut Canvas) {
        let mut g_guard = self.game.borrow_mut();
        let g = &mut *g_guard;

        if let Some((nw, nh)) = g.pending_res_change.take() {
            canvas.request_resize(nw, nh);
        }

        let total_t = ctx.time.total_time();
        let aspect = canvas.width as f32 / canvas.height.max(1) as f32;

        // 1. Setup Camera, Sky, Fog & Nearest-4 Dynamic Lights (for snappy CPU FPS)
        let cam_state = CameraState3D::from_look_at(
            g.cam_pos,
            g.cam_look,
            Vec3::UP,
            66.0f32.to_radians(),
            aspect,
            0.12,
            115.0,
        );
        canvas.set_camera_3d(cam_state);
        canvas.render_3d.fog = FogSettings {
            enabled: g.fog_enabled,
            color: if g.player_head_underwater {
                Color::rgb(14, 58, 78)
            } else {
                Color::rgb(24, 34, 54)
            },
            start: if g.player_head_underwater { 4.0 } else { 26.0 },
            end: if g.player_head_underwater { 22.0 } else { 78.0 },
        };
        canvas.render_3d.ambient_color = Color::rgb(70, 78, 98);
        canvas.render_3d.directional_lights = vec![DirectionalLight {
            direction: Vec3::new(-0.45, -1.0, -0.42).normalized(),
            color: Color::rgb(255, 244, 224),
            intensity: 1.05,
        }];

        let ppos = g.player_motor.position;
        let mut candidate_lights: Vec<(f32, PointLight)> = Vec::new();
        for (i, &tpos) in g.torches.iter().enumerate() {
            let flicker = 1.15 + (total_t * 10.0 + i as f32 * 2.1).sin() * 0.16;
            candidate_lights.push((
                tpos.distance_squared_to(ppos),
                PointLight {
                    position: tpos + Vec3::new(0.0, 0.4, 0.0),
                    color: Color::rgb(255, 165, 65),
                    intensity: flicker,
                    range: 11.0,
                },
            ));
        }
        for pk in &g.pickups {
            if !pk.collected && pk.kind == PickupKind::ChronoCrystal {
                candidate_lights.push((
                    pk.pos.distance_squared_to(ppos),
                    PointLight {
                        position: pk.pos,
                        color: Color::CYAN,
                        intensity: 1.4,
                        range: 7.5,
                    },
                ));
            }
        }
        candidate_lights.sort_by(|a, b| a.0.total_cmp(&b.0));
        canvas.render_3d.point_lights = candidate_lights.into_iter().take(4).map(|(_, l)| l).collect();

        // 2. Sky
        let sky = g.sky;
        canvas.draw_sky_3d(&sky);

        // 3. Static Architecture & Moving Platforms
        for b in &g.blocks {
            canvas.draw_mesh_3d(&b.mesh, &Mat4::from_translation(b.pos), &b.material);
        }
        for p in &g.platforms {
            canvas.draw_mesh_3d(&p.mesh, &Mat4::from_translation(p.pos), &p.material);
        }

        // Obelisk Relic
        let obelisk_model = Mat4::from_trs(
            Vec3::new(0.0, 4.35 + (total_t * 2.0).sin() * 0.25, 1.5),
            Vec3::new(0.3, total_t * 1.4, 0.2),
            Vec3::splat(1.1),
        );
        let mut relic_mat = Material3D::textured(g.tex_crystal.clone());
        relic_mat.emissive = Color::rgb(15, 70, 95);
        canvas.draw_mesh_3d(&g.mesh_pyramid, &obelisk_model, &relic_mat);

        // Torches
        let torch_mat = Material3D::solid(Color::rgb(70, 62, 58));
        for (i, &tpos) in g.torches.iter().enumerate() {
            let m = Mat4::from_trs(tpos, Vec3::ZERO, Vec3::new(0.45, 0.35, 0.45));
            canvas.draw_mesh_3d(&g.mesh_cylinder, &m, &torch_mat);
            let pulse = 0.55 + (total_t * 9.0 + i as f32).sin() * 0.12;
            canvas.draw_billboard_3d(
                tpos + Vec3::new(0.0, 0.35, 0.0),
                Vec2::new(pulse, pulse * 1.3),
                Color::rgba(255, 175, 55, 220),
                None,
            );
        }

        // Sanctum Gate
        if g.gate_active {
            let mut gate_mat = Material3D::emissive(Color::CYAN);
            gate_mat.wireframe = true;
            gate_mat.double_sided = true;
            let gate_model = Mat4::from_trs(
                g.gate_pos,
                Vec3::ZERO,
                Vec3::new(g.gate_half.x * 2.0, g.gate_half.y * 2.0, 0.35),
            );
            canvas.draw_mesh_3d(&g.mesh_cube, &gate_model, &gate_mat);
        }

        // Dynamic RigidBody3D Crates
        for c in &g.crates {
            if !c.alive {
                continue;
            }
            let mut mat = Material3D::textured(g.tex_crate.clone());
            if c.flash_timer > 0.0 {
                mat.emissive = Color::rgb(180, 180, 180);
            }
            let m = Mat4::from_trs(c.body.position, c.body.rotation, c.body.half_extents * 2.0);
            canvas.draw_mesh_3d(&g.mesh_cube, &m, &mat);
            if c.body.is_grounded {
                canvas.draw_shadow_blob_3d(
                    Vec3::new(c.body.position.x, c.body.position.y - c.body.half_extents.y, c.body.position.z),
                    0.68,
                    0.38,
                );
            }
        }

        // Pickups
        for pk in &g.pickups {
            if pk.collected {
                continue;
            }
            match pk.kind {
                PickupKind::ChronoCrystal => {
                    let mut mat = Material3D::textured(g.tex_crystal.clone());
                    mat.emissive = Color::rgb(35, 110, 145);
                    let m_top = Mat4::from_trs(
                        pk.pos + Vec3::new(0.0, 0.32, 0.0),
                        Vec3::new(0.0, pk.spin, 0.0),
                        Vec3::new(0.6, 0.75, 0.6),
                    );
                    let m_bot = Mat4::from_trs(
                        pk.pos - Vec3::new(0.0, 0.32, 0.0),
                        Vec3::new(std::f32::consts::PI, pk.spin, 0.0),
                        Vec3::new(0.6, 0.75, 0.6),
                    );
                    canvas.draw_mesh_3d(&g.mesh_pyramid, &m_top, &mat);
                    canvas.draw_mesh_3d(&g.mesh_pyramid, &m_bot, &mat);
                }
                PickupKind::HealthOrb => {
                    let mat = Material3D::emissive(Color::GREEN);
                    canvas.draw_mesh_3d(&g.mesh_sphere, &Mat4::from_trs(pk.pos, Vec3::ZERO, Vec3::splat(0.45)), &mat);
                }
                PickupKind::EnergyOrb => {
                    let mat = Material3D::emissive(Color::YELLOW);
                    canvas.draw_mesh_3d(&g.mesh_sphere, &Mat4::from_trs(pk.pos, Vec3::ZERO, Vec3::splat(0.45)), &mat);
                }
            }
        }

        // 4. 15-Bone Rigged Player Character
        if g.cam_mode == CameraViewMode::ThirdPerson {
            let override_c = if g.hurt_flash > 0.0 {
                Some(Color::RED)
            } else if g.player_motor.state == CharacterMoveState::Dash {
                Some(Color::CYAN)
            } else {
                None
            };
            draw_rigged_humanoid(
                canvas,
                &g.player_skeleton,
                &g.player_attachments,
                g,
                override_c,
                Color::BLACK,
                g.bone_debug,
                Color::rgb(90, 245, 165),
            );
            if !g.player_in_water && g.player_motor.is_on_floor {
                canvas.draw_shadow_blob_3d(
                    Vec3::new(ppos.x, g.player_motor.feet_y(), ppos.z),
                    0.58,
                    0.46,
                );
            }
        }

        // 5. 15-Bone Rigged NPCs (Friendly Scout + Hostiles + Dead Ragdolls)
        for n in &g.npcs {
            let flash = if n.hit_flash > 0.0 {
                Color::rgb(185, 185, 185)
            } else {
                Color::BLACK
            };
            let dbg_col = if n.brain.team == Team::Friendly {
                Color::CYAN
            } else {
                Color::rgb(255, 120, 90)
            };
            draw_rigged_humanoid(
                canvas,
                &n.skeleton,
                &n.attachments,
                g,
                None,
                flash,
                g.bone_debug,
                dbg_col,
            );
            if n.brain.role == NpcRole::Boss && n.alive {
                let mut ring_mat = Material3D::emissive(if n.phase_two { Color::YELLOW } else { Color::MAGENTA });
                if n.hit_flash > 0.0 {
                    ring_mat.emissive = Color::WHITE;
                }
                let halo_m = Mat4::from_trs(
                    n.motor.position + Vec3::new(0.0, 0.35, 0.0),
                    Vec3::new(0.38, total_t * 2.4, 0.0),
                    Vec3::splat(2.1),
                );
                canvas.draw_mesh_3d(&g.mesh_torus, &halo_m, &ring_mat);
            }
            if n.motor.is_on_floor && n.alive {
                canvas.draw_shadow_blob_3d(
                    Vec3::new(n.motor.position.x, n.motor.feet_y(), n.motor.position.z),
                    0.58 * (n.motor.config.radius / 0.40),
                    0.44,
                );
            }
        }

        // 6. Projectiles, Shockwaves, Flagged Water Surface, Particles
        for proj in &g.projectiles {
            let mat = Material3D::emissive(proj.color);
            let m = Mat4::from_trs(proj.pos, Vec3::ZERO, Vec3::splat(proj.radius * 2.0));
            canvas.draw_mesh_3d(&g.mesh_sphere, &m, &mat);
        }

        for sw in &g.shockwaves {
            let segs = 20;
            for s in 0..segs {
                let a0 = (s as f32 / segs as f32) * std::f32::consts::TAU;
                let a1 = ((s + 1) as f32 / segs as f32) * std::f32::consts::TAU;
                let p0 = sw.center + Vec3::new(a0.cos() * sw.radius, 0.0, a0.sin() * sw.radius);
                let p1 = sw.center + Vec3::new(a1.cos() * sw.radius, 0.0, a1.sin() * sw.radius);
                canvas.draw_line_3d(p0, p1, sw.color, true);
            }
        }

        if g.water_enabled {
            canvas.draw_mesh_3d(&g.lagoon_mesh, &Mat4::IDENTITY, &g.lagoon_mat);
        }

        for part in &g.particles {
            let alpha = ((part.life / part.max_life).clamp(0.0, 1.0) * 255.0) as u8;
            let col = Color::rgba(part.color.r, part.color.g, part.color.b, alpha);
            canvas.draw_billboard_3d(part.pos, Vec2::new(part.size, part.size), col, None);
        }

        if g.water_enabled && g.player_head_underwater {
            canvas.apply_tint_overlay(Color::rgba(14, 72, 92, 74));
        }

        g.last_triangles_drawn = canvas.render_3d.triangles_drawn;
        draw_clean_hud(canvas, ctx, g);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

fn format_move_state(motor: &CharacterMotor3D, in_water: bool) -> (&'static str, Color) {
    if in_water {
        return ("SWIM", Color::rgb(96, 218, 255));
    }
    match motor.state {
        CharacterMoveState::Idle => ("IDLE", Color::rgb(160, 172, 190)),
        CharacterMoveState::Walk => ("WALK", Color::rgb(210, 224, 240)),
        CharacterMoveState::Sprint => ("SPRINT", Color::rgb(110, 232, 165)),
        CharacterMoveState::Crouch => ("CROUCH", Color::rgb(235, 200, 95)),
        CharacterMoveState::Slide => ("SLIDE", Color::rgb(90, 230, 255)),
        CharacterMoveState::Jump => ("JUMP", Color::rgb(155, 215, 255)),
        CharacterMoveState::DoubleJump => ("FLIP", Color::rgb(165, 195, 255)),
        CharacterMoveState::Fall => ("FALL", Color::rgb(255, 185, 88)),
        CharacterMoveState::WallSlide => ("WALL", Color::rgb(125, 225, 255)),
        CharacterMoveState::Mantle => ("MANTLE", Color::rgb(110, 240, 190)),
        CharacterMoveState::LandingRecovery => ("IMPACT", Color::rgb(245, 95, 95)),
        CharacterMoveState::Roll => ("ROLL", Color::rgb(95, 240, 155)),
        CharacterMoveState::Dash => ("DASH", Color::CYAN),
        CharacterMoveState::Stagger => ("STAGGER", Color::rgb(245, 110, 95)),
        CharacterMoveState::Swim => ("SWIM", Color::rgb(96, 218, 255)),
        CharacterMoveState::Dead => ("DEAD", Color::RED),
    }
}

fn draw_clean_hud(canvas: &mut Canvas, ctx: &NodeContext, g: &mut SharedGame) {
    let w = canvas.width as f32;
    let h = canvas.height as f32;
    let s = ((h / 400.0).floor() as usize).clamp(1, 3);
    let sf = s as f32;
    let pad = 10.0 * (sf * 0.7).max(1.0);
    let char_w = 8.0 * sf;
    let line_h = 10.0 * sf;

    let panel_bg = Color::rgba(15, 18, 25, 214);
    let panel_border = Color::rgb(62, 72, 90);
    let txt_main = Color::rgb(236, 240, 248);
    let txt_muted = Color::rgb(148, 160, 178);
    let shadow = Color::rgb(6, 8, 12);

    g.ui_buttons.clear();

    // Floating NPC HP & Alert Markers
    let ppos = g.player_motor.position;
    for n in &g.npcs {
        if !n.alive || !n.active || n.brain.role == NpcRole::Boss {
            continue;
        }
        let dist = n.motor.position.distance_to(ppos);
        if n.brain.team == Team::Friendly {
            if dist < 10.0 {
                if let Some((px, ndc_z)) = canvas.project_3d_to_screen(n.motor.position + Vec3::new(0.0, 1.35, 0.0)) {
                    if (0.0..=1.0).contains(&ndc_z) && px.x > 20.0 && px.x < w - 60.0 {
                        let tag = if dist < 3.4 { "[E] Kael" } else { "Kael" };
                        canvas.draw_text_shadow(tag, Vec2::new(px.x - 16.0 * sf, px.y - 8.0 * sf), Color::rgb(120, 255, 220), shadow, s);
                    }
                }
            }
            continue;
        }
        if n.hp < n.max_hp || dist < 15.0 || n.brain.alert != AlertLevel::Unaware {
            if let Some((px, ndc_z)) = canvas.project_3d_to_screen(n.motor.position + Vec3::new(0.0, n.motor.config.standing_height * 0.72, 0.0)) {
                if (0.0..=1.0).contains(&ndc_z) && px.x > 12.0 && px.x < w - 12.0 {
                    let bw = 28.0 * sf.min(2.0);
                    let bh = 3.0 * sf.min(2.0);
                    let ratio = (n.hp / n.max_hp).clamp(0.0, 1.0);
                    canvas.draw_bar(
                        Rect2::from_xywh(px.x - bw * 0.5, px.y - bh - 4.0, bw, bh),
                        ratio,
                        Color::rgb(225, 68, 68),
                        Color::rgba(18, 20, 26, 200),
                        Color::rgb(45, 50, 62),
                    );
                    let alert_tag = match n.brain.alert {
                        AlertLevel::Suspicious | AlertLevel::Searching => Some(("?", Color::rgb(245, 195, 70))),
                        AlertLevel::Alert => Some(("!", Color::rgb(255, 78, 78))),
                        AlertLevel::Unaware => None,
                    };
                    if let Some((sym, col)) = alert_tag {
                        canvas.draw_text_shadow(sym, Vec2::new(px.x - 4.0 * sf, px.y - bh - 14.0 * sf), col, shadow, s);
                    }
                }
            }
        }
    }

    // Center crisp reticle
    if !g.menu_open && g.phase != GamePhase::Victory && g.phase != GamePhase::GameOver {
        let cx = w * 0.5;
        let cy = h * 0.5;
        let gap = 4.0 * sf.min(2.0);
        let len = 5.0 * sf.min(2.0);
        let ret_col = Color::rgba(220, 238, 248, 210);
        canvas.draw_line(Vec2::new(cx - gap - len, cy), Vec2::new(cx - gap, cy), ret_col);
        canvas.draw_line(Vec2::new(cx + gap, cy), Vec2::new(cx + gap + len, cy), ret_col);
        canvas.draw_line(Vec2::new(cx, cy - gap - len), Vec2::new(cx, cy - gap), ret_col);
        canvas.draw_line(Vec2::new(cx, cy + gap), Vec2::new(cx, cy + gap + len), ret_col);
    }

    // Damage vignette
    if g.hurt_flash > 0.0 {
        let a = ((g.hurt_flash / 0.35).clamp(0.0, 1.0) * 120.0) as u8;
        let bt = 4.0 * sf;
        let rv = Color::rgba(215, 38, 44, a);
        canvas.draw_rect(Rect2::from_xywh(0.0, 0.0, w, bt), rv, true);
        canvas.draw_rect(Rect2::from_xywh(0.0, h - bt, w, bt), rv, true);
        canvas.draw_rect(Rect2::from_xywh(0.0, 0.0, bt, h), rv, true);
        canvas.draw_rect(Rect2::from_xywh(w - bt, 0.0, bt, h), rv, true);
    }

    // 1. Top-Left Objective & Crystal Slots Card
    let obj_text = match g.phase {
        GamePhase::CollectCrystals => "Collect 3 Crystals (Bridge, Basin, Lava)",
        GamePhase::DefeatBoss => "Enter North Sanctum & Defeat Boss",
        GamePhase::Victory => "Chrono Citadel Liberated",
        GamePhase::GameOver => "Hero Fallen",
    };
    let card_w = ((obj_text.len() as f32 * char_w) + 18.0 * sf).min(w * 0.56);
    let card_h = 26.0 * sf;
    canvas.draw_panel(Rect2::from_xywh(pad, pad, card_w, card_h), panel_bg, panel_border);
    canvas.draw_text_shadow(
        &format!("CRYSTALS  {}/{}", g.crystals_collected, g.total_crystals),
        Vec2::new(pad + 6.0 * sf, pad + 4.0 * sf),
        Color::rgb(110, 228, 248),
        shadow,
        s,
    );
    for idx in 0..g.total_crystals {
        let sx = pad + card_w - (g.total_crystals - idx) as f32 * (9.0 * sf) - 4.0 * sf;
        let sy = pad + 4.0 * sf;
        let sq = 6.0 * sf;
        let slot_col = if idx < g.crystals_collected { Color::rgb(80, 232, 255) } else { Color::rgb(42, 48, 62) };
        canvas.draw_rect(Rect2::from_xywh(sx, sy, sq, sq), slot_col, true);
        canvas.draw_rect(Rect2::from_xywh(sx, sy, sq, sq), panel_border, false);
    }
    canvas.draw_text_shadow(obj_text, Vec2::new(pad + 6.0 * sf, pad + 14.5 * sf), txt_muted, shadow, s);

    // 2. Top-Center Boss Health Bar
    if let Some(boss) = g.npcs.iter().find(|n| n.brain.role == NpcRole::Boss && n.alive && n.active) {
        let bw = (w * 0.34).clamp(170.0, 380.0);
        let bx = (w - bw) * 0.5;
        let by = pad;
        canvas.draw_panel(Rect2::from_xywh(bx - 6.0 * sf, by, bw + 12.0 * sf, 22.0 * sf), panel_bg, panel_border);
        canvas.draw_text_shadow("CHRONO GUARDIAN", Vec2::new(bx, by + 3.5 * sf), txt_main, shadow, s);
        let br = (boss.hp / boss.max_hp).clamp(0.0, 1.0);
        canvas.draw_bar(
            Rect2::from_xywh(bx, by + 13.0 * sf, bw, 5.5 * sf),
            br,
            if boss.phase_two { Color::rgb(240, 175, 60) } else { Color::rgb(205, 76, 225) },
            Color::rgb(28, 20, 34),
            panel_border,
        );
    }

    // Transient Toast / Dialogue Banner (below boss bar or top-center)
    if g.toast_timer > 0.0 && !g.toast_text.is_empty() {
        let tw = ((g.toast_text.len() as f32 * char_w) + 18.0 * sf).min(w - 24.0);
        let th = 16.0 * sf;
        let tx = (w - tw) * 0.5;
        let ty = pad + 30.0 * sf;
        canvas.draw_panel(Rect2::from_xywh(tx, ty, tw, th), panel_bg, panel_border);
        canvas.draw_text_shadow(&g.toast_text, Vec2::new(tx + 8.0 * sf, ty + 4.0 * sf), g.toast_color, shadow, s);
    }

    // 3. Top-Right Stats Pill & Minimap
    let (_, _, res_tag) = RES_PRESETS[g.res_index];
    let stats_line1 = if g.combo > 1 {
        format!("SCORE {}  x{}", g.score, g.combo)
    } else {
        format!("SCORE {}", g.score)
    };
    let water_tag = if g.water_enabled { "H2O" } else { "DRY" };
    let stats_line2 = format!("{} FPS {} {} {}", ctx.time.fps(), res_tag, water_tag, g.last_triangles_drawn);
    let pill_w = ((stats_line1.len().max(stats_line2.len()) as f32 * char_w) + 12.0 * sf).max(96.0 * sf);
    let pill_h = 24.0 * sf;
    let pill_x = w - pad - pill_w;
    canvas.draw_panel(Rect2::from_xywh(pill_x, pad, pill_w, pill_h), panel_bg, panel_border);
    canvas.draw_text_shadow(&stats_line1, Vec2::new(pill_x + 6.0 * sf, pad + 3.5 * sf), Color::rgb(244, 204, 88), shadow, s);
    canvas.draw_text_shadow(&stats_line2, Vec2::new(pill_x + 6.0 * sf, pad + 13.5 * sf), txt_muted, shadow, s);

    let map_size = (64.0 * sf).min(h * 0.24);
    let map_x = w - pad - map_size;
    let map_y = pad + pill_h + 6.0 * sf;
    canvas.draw_panel(Rect2::from_xywh(map_x, map_y, map_size, map_size), panel_bg, panel_border);
    let world_to_map = |wp: Vec3| -> Vec2 {
        let nx = ((wp.x + 22.0) / 52.0).clamp(0.05, 0.95);
        let nz = ((wp.z + 31.0) / 50.0).clamp(0.05, 0.95);
        Vec2::new(map_x + nx * map_size, map_y + nz * map_size)
    };
    if g.water_enabled {
        let lag_tl = world_to_map(Vec3::new(g.lagoon.center.x - g.lagoon.half_extents.x, 0.0, g.lagoon.center.z - g.lagoon.half_extents.z));
        let lag_br = world_to_map(Vec3::new(g.lagoon.center.x + g.lagoon.half_extents.x, 0.0, g.lagoon.center.z + g.lagoon.half_extents.z));
        canvas.draw_rect(
            Rect2::from_xywh(lag_tl.x, lag_tl.y, (lag_br.x - lag_tl.x).max(4.0), (lag_br.y - lag_tl.y).max(4.0)),
            Color::rgba(28, 108, 168, 185),
            true,
        );
    }
    for b in &g.blocks {
        if b.is_wall {
            let p = world_to_map(b.pos);
            canvas.draw_rect(
                Rect2::from_xywh(p.x - sf as f32 * 0.5, p.y - sf as f32 * 0.5, sf as f32, sf as f32),
                Color::rgb(118, 126, 142),
                true,
            );
        }
    }
    for pk in &g.pickups {
        if !pk.collected && pk.kind == PickupKind::ChronoCrystal {
            canvas.draw_circle(world_to_map(pk.pos), 2.0 * sf.min(2.0), Color::CYAN, true);
        }
    }
    for n in &g.npcs {
        if n.alive {
            let col = if n.brain.team == Team::Friendly {
                Color::rgb(110, 255, 220)
            } else if n.brain.role == NpcRole::Boss {
                Color::MAGENTA
            } else {
                Color::rgb(235, 72, 72)
            };
            canvas.draw_circle(world_to_map(n.motor.position), 1.8 * sf.min(2.0), col, true);
        }
    }
    let pm = world_to_map(ppos);
    let fwd = Vec2::new(-g.cam_yaw.sin(), -g.cam_yaw.cos()) * (4.0 * sf.min(2.0));
    canvas.draw_circle(pm, 2.2 * sf.min(2.0), Color::rgb(78, 220, 138), true);
    canvas.draw_line(pm, pm + fwd, txt_main);

    // 4. Bottom-Left Vitals Card + Live Movement State Badge
    let show_o2 = g.water_enabled && (g.player_in_water || g.oxygen < 99.5);
    let rows = if show_o2 { 4 } else { 3 };
    let v_w = (146.0 * sf).min(w * 0.44);
    let row_step = 11.5 * sf;
    let v_h = rows as f32 * row_step + 8.0 * sf;
    let v_x = pad;
    let v_y = h - pad - v_h;
    canvas.draw_panel(Rect2::from_xywh(v_x, v_y, v_w, v_h), panel_bg, panel_border);

    let bar_x = v_x + 34.0 * sf;
    let bar_w = v_w - 42.0 * sf;
    let bar_h = 6.5 * sf;

    let mut cur_y = v_y + 5.0 * sf;
    canvas.draw_text_shadow("HP", Vec2::new(v_x + 6.0 * sf, cur_y - 0.5 * sf), txt_main, shadow, s);
    canvas.draw_bar(
        Rect2::from_xywh(bar_x, cur_y, bar_w, bar_h),
        g.hp / g.max_hp,
        if g.hp > 35.0 { Color::rgb(64, 205, 128) } else { Color::rgb(225, 68, 68) },
        Color::rgb(26, 30, 38),
        panel_border,
    );

    cur_y += row_step;
    canvas.draw_text_shadow("EN", Vec2::new(v_x + 6.0 * sf, cur_y - 0.5 * sf), txt_muted, shadow, s);
    canvas.draw_bar(
        Rect2::from_xywh(bar_x, cur_y, bar_w, bar_h),
        g.stamina / g.max_stamina,
        Color::rgb(240, 192, 68),
        Color::rgb(26, 30, 38),
        panel_border,
    );

    cur_y += row_step;
    let pulse_ratio = 1.0 - (g.pulse_cd / g.pulse_max_cd).clamp(0.0, 1.0);
    canvas.draw_text_shadow("PL", Vec2::new(v_x + 6.0 * sf, cur_y - 0.5 * sf), txt_muted, shadow, s);
    canvas.draw_bar(
        Rect2::from_xywh(bar_x, cur_y, bar_w, bar_h),
        pulse_ratio,
        if g.pulse_cd <= 0.0 { Color::rgb(96, 178, 255) } else { Color::rgb(78, 98, 132) },
        Color::rgb(26, 30, 38),
        panel_border,
    );

    if show_o2 {
        cur_y += row_step;
        canvas.draw_text_shadow("O2", Vec2::new(v_x + 6.0 * sf, cur_y - 0.5 * sf), Color::rgb(112, 220, 255), shadow, s);
        canvas.draw_bar(
            Rect2::from_xywh(bar_x, cur_y, bar_w, bar_h),
            g.oxygen / g.max_oxygen,
            Color::rgb(78, 196, 245),
            Color::rgb(20, 32, 42),
            panel_border,
        );
    }

    // Live Movement State Pill right next to Vitals
    let (m_label, m_col) = format_move_state(&g.player_motor, g.player_in_water);
    let fall_spd = (-g.player_motor.velocity.y).max(0.0);
    let badge_text = if g.player_motor.state == CharacterMoveState::Fall && fall_spd > 7.5 {
        format!("{} {:.0}m/s", m_label, fall_spd)
    } else {
        m_label.to_string()
    };
    let b_w = (badge_text.len() as f32 * char_w) + 12.0 * sf;
    let b_h = 15.0 * sf;
    let b_x = v_x + v_w + 6.0 * sf;
    let b_y = h - pad - b_h;
    canvas.draw_panel(Rect2::from_xywh(b_x, b_y, b_w, b_h), panel_bg, panel_border);
    canvas.draw_text_shadow(&badge_text, Vec2::new(b_x + 6.0 * sf, b_y + 3.5 * sf), m_col, shadow, s);

    // Subtle Bottom-Right Shortcut Hint
    let hint = "Tab:Menu  F2:Res  F3:Water  F4:Bones";
    let hint_x = w - pad - hint.len() as f32 * char_w;
    if hint_x > b_x + b_w + 8.0 {
        canvas.draw_text_shadow(hint, Vec2::new(hint_x, h - pad - line_h), txt_muted, shadow, s);
    }

    // 6. Pause / Settings Menu Overlay
    if g.menu_open {
        canvas.apply_tint_overlay(Color::rgba(8, 10, 14, 140));
        let mw = (368.0 * sf).min(w - 24.0);
        let mh = (242.0 * sf).min(h - 24.0);
        let mx = (w - mw) * 0.5;
        let my = (h - mh) * 0.5;
        canvas.draw_panel(Rect2::from_xywh(mx, my, mw, mh), Color::rgba(20, 24, 32, 244), Color::rgb(82, 96, 122));

        let lx = mx + 14.0 * sf;
        let mut cy = my + 10.0 * sf;
        canvas.draw_text_shadow("SETTINGS & CONTROLS", Vec2::new(lx, cy), txt_main, shadow, s);
        cy += 13.0 * sf;
        canvas.draw_line(Vec2::new(lx, cy), Vec2::new(mx + mw - 14.0 * sf, cy), panel_border);
        cy += 7.0 * sf;

        // Resolution grid (Keys 1-6)
        canvas.draw_text_shadow("Resolution (Keys 1-6):", Vec2::new(lx, cy), txt_muted, shadow, s);
        cy += 10.5 * sf;
        let btn_w = ((mw - 28.0 * sf - 10.0 * sf) / 3.0).max(40.0);
        let btn_h = 15.0 * sf;
        for (idx, (_, _, label)) in RES_PRESETS.iter().enumerate() {
            let col = idx % 3;
            let row = idx / 3;
            let bx = lx + col as f32 * (btn_w + 5.0 * sf);
            let by = cy + row as f32 * (btn_h + 4.0 * sf);
            let rect = Rect2::from_xywh(bx, by, btn_w, btn_h);
            let active = idx == g.res_index;
            canvas.draw_panel(
                rect,
                if active { Color::rgb(42, 92, 152) } else { Color::rgb(32, 37, 48) },
                if active { Color::rgb(110, 185, 255) } else { panel_border },
            );
            canvas.draw_text_shadow(&format!("{}:{}", idx + 1, label), Vec2::new(bx + 6.0 * sf, by + 3.5 * sf), txt_main, shadow, s);
            g.ui_buttons.push((rect, UiAction::SetRes(idx)));
        }
        cy += 2.0 * (btn_h + 4.0 * sf) + 5.0 * sf;

        // Feature flags row (Water & Bones)
        let half_w = (mw - 34.0 * sf) * 0.5;
        let water_rect = Rect2::from_xywh(lx, cy, half_w, btn_h);
        canvas.draw_panel(
            water_rect,
            if g.water_enabled { Color::rgb(32, 96, 128) } else { Color::rgb(32, 37, 48) },
            panel_border,
        );
        canvas.draw_text_shadow(
            if g.water_enabled { "Water: ON [F3]" } else { "Water: OFF [F3]" },
            Vec2::new(lx + 6.0 * sf, cy + 3.5 * sf),
            txt_main,
            shadow,
            s,
        );
        g.ui_buttons.push((water_rect, UiAction::ToggleWater));

        let bone_rect = Rect2::from_xywh(lx + half_w + 6.0 * sf, cy, half_w, btn_h);
        canvas.draw_panel(
            bone_rect,
            if g.bone_debug { Color::rgb(68, 92, 48) } else { Color::rgb(32, 37, 48) },
            panel_border,
        );
        canvas.draw_text_shadow(
            if g.bone_debug { "Bones: ON [F4]" } else { "Bones: OFF [F4]" },
            Vec2::new(bone_rect.position.x + 6.0 * sf, cy + 3.5 * sf),
            txt_main,
            shadow,
            s,
        );
        g.ui_buttons.push((bone_rect, UiAction::ToggleBones));
        cy += btn_h + 4.0 * sf;

        // Camera & Fog row
        let cam_rect = Rect2::from_xywh(lx, cy, half_w, btn_h);
        canvas.draw_panel(cam_rect, Color::rgb(32, 37, 48), panel_border);
        canvas.draw_text_shadow(
            match g.cam_mode {
                CameraViewMode::ThirdPerson => "Cam: 3rd Person [V]",
                CameraViewMode::FirstPerson => "Cam: 1st Person [V]",
            },
            Vec2::new(lx + 6.0 * sf, cy + 3.5 * sf),
            txt_main,
            shadow,
            s,
        );
        g.ui_buttons.push((cam_rect, UiAction::ToggleCamera));

        let fog_rect = Rect2::from_xywh(lx + half_w + 6.0 * sf, cy, half_w, btn_h);
        canvas.draw_panel(fog_rect, Color::rgb(32, 37, 48), panel_border);
        canvas.draw_text_shadow(
            if g.fog_enabled { "Fog: ON [G]" } else { "Fog: OFF [G]" },
            Vec2::new(fog_rect.position.x + 6.0 * sf, cy + 3.5 * sf),
            txt_main,
            shadow,
            s,
        );
        g.ui_buttons.push((fog_rect, UiAction::ToggleFog));
        cy += btn_h + 8.0 * sf;

        // Controls guide
        for line in [
            "WASD: Move   Shift: Sprint   Ctrl: Crouch/Slide/Roll",
            "Space: Jump/2xJump/WallJump  Q: Dash  E: Talk/Melee",
            "LMB/F: Shoot   RMB/C: Pulse  Mouse/Arrows: Look",
        ] {
            canvas.draw_text_shadow(line, Vec2::new(lx, cy), txt_muted, shadow, s);
            cy += 9.5 * sf;
        }
        cy += 5.0 * sf;

        let res_btn = Rect2::from_xywh(lx, cy, half_w, btn_h);
        canvas.draw_panel(res_btn, Color::rgb(38, 108, 72), Color::rgb(82, 185, 130));
        canvas.draw_text_shadow("Resume [Tab]", Vec2::new(lx + 8.0 * sf, cy + 3.5 * sf), txt_main, shadow, s);
        g.ui_buttons.push((res_btn, UiAction::Resume));

        let rst_btn = Rect2::from_xywh(lx + half_w + 6.0 * sf, cy, half_w, btn_h);
        canvas.draw_panel(rst_btn, Color::rgb(82, 42, 46), Color::rgb(175, 86, 92));
        canvas.draw_text_shadow("Restart [R]", Vec2::new(rst_btn.position.x + 8.0 * sf, cy + 3.5 * sf), txt_main, shadow, s);
        g.ui_buttons.push((rst_btn, UiAction::Restart));
    } else if g.phase == GamePhase::Victory || g.phase == GamePhase::GameOver {
        canvas.apply_tint_overlay(Color::rgba(8, 10, 14, 120));
        let bw = (260.0 * sf).min(w - 24.0);
        let bh = 64.0 * sf;
        let bx = (w - bw) * 0.5;
        let by = (h - bh) * 0.5;
        canvas.draw_panel(Rect2::from_xywh(bx, by, bw, bh), panel_bg, panel_border);
        let (title, col) = if g.phase == GamePhase::Victory {
            ("CITADEL LIBERATED", Color::rgb(78, 220, 138))
        } else {
            ("HERO FALLEN", Color::rgb(235, 78, 78))
        };
        canvas.draw_text_shadow(title, Vec2::new(bx + 16.0 * sf, by + 12.0 * sf), col, shadow, s);
        canvas.draw_text_shadow(
            &format!("Final Score: {}   |   Press [R] to Restart", g.score),
            Vec2::new(bx + 16.0 * sf, by + 32.0 * sf),
            txt_main,
            shadow,
            s,
        );
    }
}

fn parse_resolution(arg: &str) -> Option<(usize, usize)> {
    let raw = arg.trim().to_lowercase();
    if let Some((ws, hs)) = raw.split_once('x') {
        if let (Ok(w), Ok(h)) = (ws.parse::<usize>(), hs.parse::<usize>()) {
            if w >= 320 && h >= 200 {
                return Some((w, h));
            }
        }
    }
    None
}

fn main() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();

    let mut mode = if env::var("DISPLAY").is_ok() || env::var("WAYLAND_DISPLAY").is_ok() {
        EngineMode::Window
    } else {
        EngineMode::Terminal
    };
    let mut frames_limit = None;
    let mut screenshot_path: Option<String> = None;
    let mut res_idx = 1usize; // Default 800x450 for fast CPU software rendering
    let mut custom_res: Option<(usize, usize)> = None;
    let mut water_enabled = false;
    let mut bone_debug = false;

    for arg in &args[1..] {
        match arg.as_str() {
            "--term" | "-t" => mode = EngineMode::Terminal,
            "--window" | "-w" => mode = EngineMode::Window,
            "--headless" | "-h" => mode = EngineMode::Headless,
            "--water" => water_enabled = true,
            "--bones" => bone_debug = true,
            s if s.starts_with("--frames=") => {
                frames_limit = Some(s[9..].parse::<u64>().unwrap_or(180));
            }
            s if s.starts_with("--screenshot=") => {
                screenshot_path = Some(s[13..].to_string());
            }
            s if s.starts_with("--res=") => {
                let val = &s[6..];
                if let Some((idx, &(w, h, _))) = RES_PRESETS
                    .iter()
                    .enumerate()
                    .find(|(_, &(pw, ph, tag))| val.eq_ignore_ascii_case(tag) || val == format!("{}x{}", pw, ph))
                {
                    res_idx = idx;
                    custom_res = Some((w, h));
                } else if let Some((w, h)) = parse_resolution(val) {
                    custom_res = Some((w, h));
                }
            }
            _ => {}
        }
    }

    let (win_w, win_h) = custom_res.unwrap_or((RES_PRESETS[res_idx].0, RES_PRESETS[res_idx].1));
    println!(
        "[Nodus 3D] Launching Chrono Citadel 3D ({}x{}, mode: {:?}, water: {}, bones: {})",
        win_w, win_h, mode, water_enabled, bone_debug
    );
    let mut app = App::new("Nodus Engine - Chrono Citadel 3D", win_w, win_h, mode);
    app.max_frames = frames_limit;
    app.skip_auto_clear = true;

    let shared = Rc::new(RefCell::new(SharedGame::new(res_idx, water_enabled, bone_debug)));
    let root = app.set_root(Node3D::new("ChronoCitadel"));
    app.add_child(root, World3DNode::new("World3D", shared.clone()));

    app.run()?;

    let g = shared.borrow();
    println!(
        "[Nodus 3D] Finished {} frames | Res: {}x{} | Triangles: {} | Water: {} | State: {:?} | Pos: ({:.2}, {:.2}, {:.2})",
        app.time.frame_count(),
        app.canvas.width,
        app.canvas.height,
        g.last_triangles_drawn,
        g.water_enabled,
        g.player_motor.state,
        g.player_motor.position.x,
        g.player_motor.position.y,
        g.player_motor.position.z
    );

    if let Some(ref ppm_path) = screenshot_path {
        save_as_ppm(&app.canvas, ppm_path)
            .map_err(|e| format!("Failed to save PPM '{}': {}", ppm_path, e))?;
        println!("[Nodus 3D] Saved screenshot to {}", ppm_path);
    }

    Ok(())
}
