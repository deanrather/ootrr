use crate::ainb::{audit, Ainb, Input};
use crate::enemy_rando::plan::Pick as Pk;
use crate::error::{Error as E, Res};
use crate::murmur::murmur3_32 as m32;
use crate::qol::Have as Hv;
use crate::romfs::Romfs as Rf;
use crate::staging::Out as Ot;

const BOOL: usize = 1;
const IN_BOOL: usize = 16;
const OUT_BOOL: usize = 4;
const MULTI: usize = 8;
const SIMPLE: &str = "ActorLogicSimpleActor";
const FLAG_USED: u32 = 2 << 30;

const KEEP_INS: [&str; 3] = ["Logic_Create", "Logic_Delete", "RespawnTrigger"];

struct Rule {
    ainb: &'static str,
    node: &'static str,
    orig: &'static str,
    hashes: &'static [u64],
    ports: &'static [(i16, i16)],
    cut: &'static [i16],
}

const RULES: &[Rule] = &[
    Rule {
        ainb: "Logic/WaterTemple_Level_Room_22_Prefab_84cd.logic.module.ainb",
        node: "ActorLogicDarkLink",
        orig: "Enemy_MiddleBoss_DarkLink",
        hashes: &[0x4974_2020_72be_aec6],
        ports: &[(0, 0), (3, 0), (2, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/Enemy_MiddleBoss_BigOcto_Prefab_076e.logic.module.ainb",
        node: "ActorLogicEnemyMiddleBossBigOcto",
        orig: "Enemy_MiddleBoss_BigOcto",
        hashes: &[0xe86c_b93b_c02d_b550],
        ports: &[(2, 0)],
        cut: &[5, 6],
    },
    Rule {
        ainb: "Logic/DeathMountainTrail_Child_Prefab_37f2.logic.module.ainb",
        node: "ActorLogicEnemyTektite",
        orig: "Enemy_Tektite_Red",
        hashes: &[0x949b_a17b_bf33_e0f6, 0xd11a_f6a7_136a_7ebc],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/DeathMountainTrail_Adult_Prefab_8339.logic.module.ainb",
        node: "ActorLogicEnemyTektite",
        orig: "Enemy_Tektite_Red",
        hashes: &[0x33dc_738b_ac34_fcf0, 0xbe46_b91d_041b_cf4d, 0xebeb_99f6_3bd0_6c13],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/ZoraRiver_Child_Prefab_61ca.logic.module.ainb",
        node: "ActorLogicEnemyTektite",
        orig: "Enemy_Tektite_Blue",
        hashes: &[0x4bd7_8821_b2c2_9a99, 0x93cf_7332_a641_d6f7, 0x981c_4346_c280_25ac, 0xe3cd_1b69_d3e0_9e35],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/WaterTemple_Level_Room_10_Prefab_5812.logic.module.ainb",
        node: "ActorLogicEnemyTektite",
        orig: "Enemy_Tektite_Blue",
        hashes: &[0x1f3a_866c_017d_bf42, 0xaddb_2f74_9646_fa73, 0xbb20_b521_e933_092a],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/WaterTemple_Level_Room_15_Prefab_692d.logic.module.ainb",
        node: "ActorLogicEnemyTektite",
        orig: "Enemy_Tektite_Blue",
        hashes: &[0x04a5_e7a5_4cfe_e0b2, 0xad38_cd02_1819_4092, 0xe793_836a_093c_ed12],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/InsideGanonCastle_Level_Room_10_Prefab_b27b.logic.module.ainb",
        node: "ActorLogicEnemyBubbleBase",
        orig: "Enemy_Bubble_Red",
        hashes: &[0x694c_99ec_f4c1_e44d, 0xb290_1e4d_3fbf_876a, 0xbb92_cba0_597a_49ea],
        ports: &[(0, 0), (4, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/IceCavern_Level_Room_10_Prefab_de1c.logic.module.ainb",
        node: "ActorLogicEnemyKeese",
        orig: "Enemy_Keese",
        hashes: &[0x800a_538d_f91f_7f52, 0xa14e_10e3_40f1_34da],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/ForestTemple_Level_Room_23_Prefab_7e31.logic.module.ainb",
        node: "ActorLogicWallmaster",
        orig: "Enemy_Wallmaster",
        hashes: &[0x4d7e_4778_9c6f_2627],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/InsideGanonCastle_Level_Room_17_Prefab_396d.logic.module.ainb",
        node: "ActorLogicWallmaster",
        orig: "Enemy_Wallmaster",
        hashes: &[0x2a45_7ff5_1d69_5e73, 0x9360_737c_9b81_8fbd, 0xfb67_1b27_190c_be84],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/DeathMountainTrail_Child_Prefab_84f0.logic.module.ainb",
        node: "ActorLogicEnemyTektite",
        orig: "Enemy_Tektite_Red",
        hashes: &[
            0x1c14_d73d_90a2_8b79,
            0x498f_0c19_6db7_b2d2,
            0x8add_6f05_53f4_19f3,
            0xb831_e8ff_4281_c5bb,
            0xba54_d3d3_81b6_9858,
            0xfb00_1650_712f_186a,
        ],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/ShadowTemple_Level_Room_B3FB4F_F_Prefab_6cf3.logic.module.ainb",
        node: "ActorLogicEnemyKeese",
        orig: "Enemy_Keese",
        hashes: &[0x687d_9f8f_c2a6_6530, 0x6a09_4e28_f9f1_261d, 0xdaf6_0389_b033_32ec, 0xeaee_25f9_c225_24f5],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/FireTemple_Level_Room_10_Prefab_1bf8.logic.module.ainb",
        node: "ActorLogicEnemyKeese",
        orig: "Enemy_Keese",
        hashes: &[0x1e4e_5cf3_10db_1ee9, 0x3ee7_33d5_ca58_19e6, 0x6dae_0d4a_f9be_8313, 0xfde5_3852_3597_15f1],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/HyruleField_LakeHylia_Adult_Prefab_4174.logic.module.ainb",
        node: "ActorLogicEnemyTektite",
        orig: "Enemy_Tektite_Blue",
        hashes: &[
            0x082a_4f6f_a768_dec2,
            0x115c_360e_b18f_3aa3,
            0x176d_2d72_0afd_767b,
            0x193d_f07a_716f_3e6b,
            0x2be8_5c46_2adf_026b,
            0x4015_045b_1f67_0d29,
            0x4989_ab61_15da_3f72,
            0x4b81_bcf4_50cf_3146,
            0x5d35_4109_0948_394d,
            0x5dcd_510b_2d02_37a3,
            0x6c94_a1c9_343a_850d,
            0x9c34_a35e_088a_d1d4,
            0xc315_4381_18ea_8f75,
            0xc88c_12e0_0f43_3fa4,
            0xd22f_5d3b_8fb5_20a8,
            0xd555_5b0a_82d3_0da1,
            0xe047_b675_ec7a_5dc7,
            0xe883_7185_34df_1791,
            0xfb42_98f7_42c5_c14b,
            0xfded_d8ce_67a1_455c,
            0xfe02_cb2b_ec62_f963,
        ],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/ForestTemple_Level_Room_06_Prefab_61dc.logic.module.ainb",
        node: "ActorLogicSimpleEnemy",
        orig: "Enemy_Stalfos_Weak",
        hashes: &[0x16bf_797c_856d_dcc9, 0x9216_91d2_cb1b_a63b],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/Enemy_Scrub_Mad_Set_01_f284.logic.module.ainb",
        node: "ActorLogicSimpleEnemy",
        orig: "Enemy_Scrub_Mad",
        hashes: &[
            0x0082_a06b_47e4_46a1,
            0x10a5_2589_516e_ad3b,
            0x3175_13dc_a107_ff06,
            0x32fd_5d11_1bf9_bb58,
            0x382a_1526_c27a_22a5,
            0x3f0b_b048_ed2d_3cf5,
            0x4797_38a3_b5ff_f501,
            0x4cd1_a6a8_66b4_1ca8,
            0x4f71_3419_9357_b6ee,
            0x50f4_2137_34c8_2164,
            0x55f5_95b1_7492_b7c5,
            0x71ac_dd96_00d7_c81a,
            0x7265_06d8_1114_e609,
            0x7bab_8198_2d26_b4c9,
            0x8d3c_f72e_7644_9973,
            0x963e_73dd_48b5_eaca,
            0xa1c6_9c80_db0f_f055,
            0xa861_90c2_7833_9ea5,
            0xaf6b_9735_aa20_305f,
            0xdc07_06d4_fb6a_8761,
            0xdd8b_173d_d299_0084,
            0xe0ac_faad_ea90_024d,
            0xe9dd_6bcf_441a_85ca,
            0xfd28_f541_e45d_1407,
        ],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/BottomOfTheWell_Level_Room_01_Prefab_be99.logic.module.ainb",
        node: "ActorLogicEnemyBubbleBase",
        orig: "Enemy_Bubble_Green_Big",
        hashes: &[0x1a02_0e7a_1619_74ed, 0x419e_9f6e_c443_6619],
        ports: &[(0, 0), (4, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/Gimmick_SolarSwitch_Wallmaster_3ab4.logic.module.ainb",
        node: "ActorLogicWallmaster",
        orig: "Enemy_Wallmaster",
        hashes: &[0x4ea8_01cb_d839_959f],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/WaterTemple_Level_Room_12_Prefab_0be5.logic.module.ainb",
        node: "ActorLogicEnemyShellBlade",
        orig: "Enemy_ShellBlade",
        hashes: &[0x0eaa_bfaa_e361_b8c5, 0x1db9_21a9_8e8b_b23b],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/Enemy_Anubis_Set_4d6e.logic.module.ainb",
        node: "ActorLogicAnubis",
        orig: "Enemy_Anubis",
        hashes: &[0x3698_ad7b_07ee_c05e, 0x6021_82ec_eb42_77a0, 0x8846_9fe5_28b2_5caa, 0xafea_6c78_fd74_fbdb],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/BottomOfTheWell_Level_Room_01_Prefab_5bbb.logic.module.ainb",
        node: "ActorLogicWallmaster",
        orig: "Enemy_Wallmaster",
        hashes: &[0x6f88_4669_d477_5aa9],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/BottomOfTheWell_Level_Room_03Prefab_c5fb.logic.module.ainb",
        node: "ActorLogicEnemyKeese",
        orig: "Enemy_Keese",
        hashes: &[0x567c_65be_d3f2_41c5, 0x5db2_353b_1404_ca4e, 0xb6f3_d315_6259_0b92, 0xc1de_10fa_c4d9_d93a],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/DeathMountainCrater_Adult_Prefab_0180.logic.module.ainb",
        node: "ActorLogicEnemyBubbleBase",
        orig: "Enemy_Bubble_Red",
        hashes: &[0x7476_1bfa_34bb_5e52, 0x932d_5ab7_e32a_ded8, 0xbebc_0678_4bec_4b8a, 0xd942_86ba_dfa3_7e5b],
        ports: &[(0, 0), (4, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/DeathMountainTrail_Adult_Prefab_3c05.logic.module.ainb",
        node: "ActorLogicEnemyTektite",
        orig: "Enemy_Tektite_Red",
        hashes: &[0x1cdd_7890_9046_ab7d],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/Enemy_Guay_NightOnly_b8e8.logic.module.ainb",
        node: "ActorLogicEnemyGuayFixed",
        orig: "Enemy_Guay_Fixed",
        hashes: &[
            0x0b17_aec7_1ec1_8a9b,
            0x1977_d39f_5606_8d75,
            0x7d68_f810_c1db_3a0e,
            0x9d3e_0d43_a23e_400f,
            0xedf1_a12c_bcf9_9bb5,
        ],
        ports: &[(0, 0), (4, 1)],
        cut: &[2],
    },
    Rule {
        ainb: "Logic/Enemy_Poe_Hyrule_PopupSet_Prefab_b4ac.logic.module.ainb",
        node: "ActorLogicSimpleEnemy",
        orig: "Enemy_Poe_Hyrule",
        hashes: &[0x3f00_914c_1406_df1f, 0xac65_c10e_3ec9_ada9],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/FireTemple_Level_Room_01_Prefab_17af.logic.module.ainb",
        node: "ActorLogicEnemyBubbleBase",
        orig: "Enemy_Bubble_Red",
        hashes: &[0x1edb_52d2_a597_4bc2, 0x5ffa_4b99_8917_341f],
        ports: &[(0, 0), (4, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/FireTemple_Level_Room_01_Prefab_1a58.logic.module.ainb",
        node: "ActorLogicEnemyBubbleBase",
        orig: "Enemy_Bubble_Red",
        hashes: &[0xebba_675b_a325_3e6f],
        ports: &[(0, 0), (4, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/FireTemple_Level_Room_01_Prefab_9dc1.logic.module.ainb",
        node: "ActorLogicEnemyBubbleBase",
        orig: "Enemy_Bubble_Red",
        hashes: &[0x8e70_305d_9a6b_a3b5, 0x93b5_6df1_08fd_332a, 0x958a_8b86_37fe_499a],
        ports: &[(0, 0), (4, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/FireTemple_Level_Room_01_Prefab_f3f2.logic.module.ainb",
        node: "ActorLogicEnemyBubbleBase",
        orig: "Enemy_Bubble_Red",
        hashes: &[0x04c8_be0e_5975_9e82, 0x7c37_12d7_f06d_f159],
        ports: &[(0, 0), (4, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/FireTemple_Level_Room_08_Prefab_eaab.logic.module.ainb",
        node: "ActorLogicEnemyBubbleBase",
        orig: "Enemy_Bubble_Red",
        hashes: &[0x6a37_2fa5_317e_633f, 0x8d32_1a43_8faf_b3d9, 0x9eff_e216_6a30_8420, 0xa009_1eec_c6f3_4d37],
        ports: &[(0, 0), (4, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/FireTemple_Level_Room_16_Bubbles_00_8acf.logic.module.ainb",
        node: "ActorLogicEnemyBubbleBase",
        orig: "Enemy_Bubble_Red",
        hashes: &[
            0x01c3_3186_9458_6f9c,
            0x033a_297f_54ac_f7ed,
            0x183a_bc15_8edb_3a84,
            0x34ca_8b61_e979_579b,
            0x460c_fbb4_6eea_7096,
            0x6c99_489c_06ac_01b2,
            0x9f0e_0fef_7795_076f,
            0xcf7a_5b12_5130_2066,
            0xd83f_3a96_04aa_d4aa,
            0xdcbc_fa1c_f4cf_712a,
        ],
        ports: &[(0, 0), (4, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/ForestTemple_Level_Room_01_Prefab_c0f3.logic.module.ainb",
        node: "ActorLogicEnemySkulltula",
        orig: "Enemy_Skulltula",
        hashes: &[0xb50e_8223_00d3_d562],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/ForestTemple_Level_Room_04_Prefab_d678.logic.module.ainb",
        node: "ActorLogicEnemyBubbleBase",
        orig: "Enemy_Bubble_Blue",
        hashes: &[0x3689_2cbe_57d8_cde3],
        ports: &[(0, 0), (4, 1)],
        cut: &[2],
    },
    Rule {
        ainb: "Logic/ForestTemple_Level_Room_05_Prefab_e2d1.logic.module.ainb",
        node: "ActorLogicEnemyBubbleBase",
        orig: "Enemy_Bubble_Blue",
        hashes: &[0x567b_f3fa_73e4_7d72],
        ports: &[(0, 0), (4, 1)],
        cut: &[2],
    },
    Rule {
        ainb: "Logic/ForestTemple_Level_Room_06_Prefab_6b8c.logic.module.ainb",
        node: "ActorLogicSimpleEnemy",
        orig: "Enemy_Stalfos_Weak",
        hashes: &[0x551f_0ba3_5827_14ea, 0xd8ed_dfbe_6a1d_8c7b, 0xeb8b_927a_5e5f_64dc],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/ForestTemple_Level_Room_11_Prefab_b6f2.logic.module.ainb",
        node: "ActorLogicWallmaster",
        orig: "Enemy_Wallmaster",
        hashes: &[0x83f6_b86e_8f4f_6d29],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/ForestTemple_Level_Room_21_Prefab_eac1.logic.module.ainb",
        node: "ActorLogicEnemyBubbleBase",
        orig: "Enemy_Bubble_Blue",
        hashes: &[0x7dec_2b22_d436_7a1b, 0xad0b_4c3f_79a8_d2b5],
        ports: &[(0, 0), (4, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/ForestTemple_Level_Room_26_Prefab_2214.logic.module.ainb",
        node: "ActorLogicWallmaster",
        orig: "Enemy_Wallmaster",
        hashes: &[0x378c_b8ec_782e_fb03],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/GerudoTrainingGround_Level_Room_01_Prefab_dd8b.logic.module.ainb",
        node: "ActorLogicSimpleEnemy",
        orig: "Enemy_Stalfos",
        hashes: &[0x616f_c451_aa07_73c2, 0xaa5b_b8f4_2e25_b8ef, 0xae94_92a5_cba2_55ac, 0xfc0e_11f3_bbc8_0a83],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/GerudoTrainingGround_Level_Room_05_Prefab_0136.logic.module.ainb",
        node: "ActorLogicEnemyKeese",
        orig: "Enemy_Keese_Fire",
        hashes: &[0xabf5_7f93_0bd4_4998, 0xebd2_3f38_0f96_5bb7],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/GerudoTrainingGround_Level_Room_06_Prefab_c128.logic.module.ainb",
        node: "ActorLogicEnemyBubbleBase",
        orig: "Enemy_Bubble_Red",
        hashes: &[0x1d13_71e6_262c_5131],
        ports: &[(0, 0), (4, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/GerudoTrainingGround_Level_Room_09_Prefab_7295.logic.module.ainb",
        node: "ActorLogicEnemyShellBlade",
        orig: "Enemy_ShellBlade",
        hashes: &[0x411d_6431_2650_d522, 0xc5a6_83a0_8b56_c83b],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/HidingHole_Level_Hole_03_Prefab_596b.logic.module.ainb",
        node: "ActorLogicEnemyTektite",
        orig: "Enemy_Tektite_Blue",
        hashes: &[0x24c0_f175_a8f6_6a37, 0xbee2_f96a_24f4_2b0a],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/HidingHole_Level_Hole_05_Prefab_2926.logic.module.ainb",
        node: "ActorLogicEnemyReDead",
        orig: "Enemy_ReDead_AlwaysRespawn",
        hashes: &[0x6475_26c5_a396_9bd4, 0x7150_665e_29c7_b4f4, 0x9f9e_01b1_af38_fc50, 0xc377_414e_2171_2d70],
        ports: &[(0, 0), (2, 0), (4, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/HidingHole_Level_Hole_06_Prefab_595b.logic.module.ainb",
        node: "ActorLogicEnemySkulltula",
        orig: "Enemy_Skulltula",
        hashes: &[0xbf3e_9370_9091_a49e, 0xd108_5e19_1c34_dfc8],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/HidingHole_Level_Hole_07_Prefab_131c.logic.module.ainb",
        node: "ActorLogicEnemySkulltula",
        orig: "Enemy_Skulltula",
        hashes: &[0x71f7_a4be_b586_811d, 0xf4f5_be47_3844_40cb],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/HidingHole_Level_Hole_33_Prefab_78b7.logic.module.ainb",
        node: "ActorLogicEnemySkulltula",
        orig: "Enemy_Skulltula",
        hashes: &[0xc3a2_509c_aa6a_291a],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/HidingHole_Level_Hole_34_Prefab_05de.logic.module.ainb",
        node: "ActorLogicSimpleEnemy",
        orig: "Enemy_Skullwalltula",
        hashes: &[
            0x1fb8_e720_52e7_163a,
            0x3aa7_a8eb_e1be_d714,
            0x3f30_06c8_6431_b57b,
            0x463a_11ce_2352_57c4,
            0x4b28_364f_2d38_220f,
            0x6488_303d_a2d9_9fa0,
            0x67ba_1fe3_d1b3_1bfe,
            0x6cb1_1fd9_6af0_346f,
            0xc93b_6d91_21bf_c44c,
            0xd33b_aec4_f0c7_93b5,
        ],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/HyruleField_Adult_Level_Prefab_912d.logic.module.ainb",
        node: "ActorLogicSimpleEnemy",
        orig: "Enemy_Poe_Hyrule",
        hashes: &[0x57aa_2b57_6f61_d495, 0xf3fa_f590_e493_08eb],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/HyruleField_Adult_Level_Prefab_bc97.logic.module.ainb",
        node: "ActorLogicSimpleEnemy",
        orig: "Enemy_Skullwalltula",
        hashes: &[0xf26b_1e72_87e9_438e],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/InsideGanonCastle_Level_Room_12_Prefab_6f15.logic.module.ainb",
        node: "ActorLogicEnemyKeese",
        orig: "Enemy_Keese_Truth",
        hashes: &[0x6c07_6e3b_b161_4d72, 0x7320_49a8_a14c_eb24, 0xb846_716c_b942_4adf],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/InsideGanonCastle_Level_Room_12_Prefab_6f15.logic.module.ainb",
        node: "ActorLogicEnemySkulltula",
        orig: "Enemy_Skulltula_Truth",
        hashes: &[0x25df_4046_561d_2f54],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/InsideGanonCastle_Level_Room_15_Prefab_3c3b.logic.module.ainb",
        node: "ActorLogicWallmaster",
        orig: "Enemy_Wallmaster",
        hashes: &[0x7426_4ead_447a_2fcf],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/InsideGanonCastle_Level_Room_22_Prefab_f5f8.logic.module.ainb",
        node: "ActorLogicSimpleEnemy",
        orig: "Enemy_Stalfos",
        hashes: &[0x42e9_8490_7f63_9cad, 0x667f_3566_82c6_155a],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/InsideGanonCastle_Level_Room_24_Prefab_6066.logic.module.ainb",
        node: "ActorLogicSimpleEnemy",
        orig: "Enemy_IronKnuckle_Black",
        hashes: &[0x4892_2892_0fa0_060b, 0x6b81_391b_ef01_efe8],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/InsideTheDekuTree_Level_Room_A_Prefab_66a2.logic.module.ainb",
        node: "ActorLogicEnemySkulltula",
        orig: "Enemy_Skulltula",
        hashes: &[0x0293_d137_329d_8d91],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/InsideTheDekuTree_Level_Room_A_Prefab_66a2.logic.module.ainb",
        node: "ActorLogicSimpleEnemy",
        orig: "Enemy_Skullwalltula",
        hashes: &[0x25e1_7142_59d3_71a1, 0xe098_f664_3e3f_6005],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/InsideTheDekuTree_Level_Room_A_Prefab_e8ce.logic.module.ainb",
        node: "ActorLogicEnemySkulltula",
        orig: "Enemy_Skulltula",
        hashes: &[0x2aa8_fc48_ece9_57a6],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/InsideTheDekuTree_Level_Room_H_Prefab_d916.logic.module.ainb",
        node: "ActorLogicEnemySkulltula",
        orig: "Enemy_Skulltula",
        hashes: &[0x68fc_4b31_150a_5f3d],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/RoyalFamilyTomb_Common_eea8.logic.module.ainb",
        node: "ActorLogicEnemyKeese",
        orig: "Enemy_Keese",
        hashes: &[
            0x2c53_44aa_5c22_2122,
            0x3084_3dad_7976_f0fa,
            0x62a0_218c_0210_47f1,
            0x7fdb_d27c_11f2_e642,
            0x872a_90fd_372a_b15a,
            0x9b68_efc6_a861_c030,
            0xad07_f740_d591_7d08,
            0xb8a2_09d8_a2f2_4c4d,
        ],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/SacredForestMeadow_Adult_Prefab_3bb0.logic.module.ainb",
        node: "ActorLogicMoblin",
        orig: "Enemy_Moblin",
        hashes: &[0x1671_480c_2777_8737, 0x735a_be61_d984_63ac, 0x75a8_3a3a_e82e_e110, 0xc131_ab04_7801_ac08],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/ShadowTemple_Level_Room_B1F_B_Prefab_f2a9.logic.module.ainb",
        node: "ActorLogicWallmaster",
        orig: "Enemy_Wallmaster",
        hashes: &[0x983a_b127_68dc_dc34],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/ShadowTemple_Level_Room_B1F_C_Prefab_95d1.logic.module.ainb",
        node: "ActorLogicEnemyKeese",
        orig: "Enemy_Keese",
        hashes: &[0x1eb3_55d5_ec71_8e75, 0xfe14_0308_26f0_2f2e],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/ShadowTemple_Level_Room_B1F_C_Prefab_95d1.logic.module.ainb",
        node: "ActorLogicEnemyReDead",
        orig: "Enemy_ReDead",
        hashes: &[0x72ae_1363_f5f7_34fa],
        ports: &[(0, 0), (2, 0), (4, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/ShadowTemple_Level_Room_B2F_B_Prefab_3238.logic.module.ainb",
        node: "ActorLogicEnemyReDead",
        orig: "Enemy_Gibdo",
        hashes: &[0x4093_cb0e_670d_2c01, 0x9e3d_5b65_79ca_a457],
        ports: &[(0, 0), (2, 0), (4, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/ShadowTemple_Level_Room_B3FB4F_B_Prefab_2f75.logic.module.ainb",
        node: "ActorLogicSimpleEnemy",
        orig: "Enemy_Stalfos",
        hashes: &[0x97d9_c344_0aa2_be78],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/ShadowTemple_Level_Room_B3FB4F_B_Prefab_61fd.logic.module.ainb",
        node: "ActorLogicEnemyBubbleBase",
        orig: "Enemy_Bubble_Red",
        hashes: &[0xd7f0_0dd8_bc03_20d6],
        ports: &[(0, 0), (4, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/ShadowTemple_Level_Room_B3FB4F_D_Prefab_3462.logic.module.ainb",
        node: "ActorLogicEnemyKeese",
        orig: "Enemy_Keese_Fire",
        hashes: &[0x1c2e_21b8_307e_aa25, 0xd693_6c47_0ce1_0426, 0xe054_114c_a68f_1a49],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/ShadowTemple_Level_Room_B3FB4F_H_Prefab_2671.logic.module.ainb",
        node: "ActorLogicEnemyReDead",
        orig: "Enemy_ReDead",
        hashes: &[0x08ba_8b12_d7df_10cb, 0x440a_5936_7dbd_98d3],
        ports: &[(0, 0), (2, 0), (4, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/ShadowTemple_Level_Room_B3FB4F_I_Prefab_ff08.logic.module.ainb",
        node: "ActorLogicEnemyReDead",
        orig: "Enemy_Gibdo",
        hashes: &[0x9d5b_52fe_bbc8_7f14, 0xe212_915b_8d50_fcc7],
        ports: &[(0, 0), (2, 0), (4, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/ShadowTemple_Level_Room_B3FB4F_M_Prefab_dd4b.logic.module.ainb",
        node: "ActorLogicEnemyReDead",
        orig: "Enemy_ReDead",
        hashes: &[0x2cc2_0d41_f844_420e, 0x4461_6796_9966_2532],
        ports: &[(0, 0), (2, 0), (4, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/SpiritTemple_Level_Room_02_Prefab_7258.logic.module.ainb",
        node: "ActorLogicEnemyKeese",
        orig: "Enemy_Keese",
        hashes: &[0x0dd2_a195_0388_164c, 0xaebf_6a6b_acaa_d2bd, 0xb3c9_32fa_61b3_90d5, 0xd6a6_40e6_a41d_6bfd],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/SpiritTemple_Level_Room_03_Prefab_93cd.logic.module.ainb",
        node: "ActorLogicSimpleEnemy",
        orig: "Enemy_Stalfos_ForChild",
        hashes: &[0xf4f9_1977_565a_b5eb],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/SpiritTemple_Level_Room_03_Prefab_e2d9.logic.module.ainb",
        node: "ActorLogicEnemyBubbleBase",
        orig: "Enemy_Bubble_Green",
        hashes: &[0x0607_908c_0bc8_1f0b, 0x3012_e6a8_31bf_64c5],
        ports: &[(0, 0), (4, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/SpiritTemple_Level_Room_05_Prefab_2f1b.logic.module.ainb",
        node: "ActorLogicWallmaster",
        orig: "Enemy_Wallmaster",
        hashes: &[0x3893_83ad_24e8_7fd3],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/SpiritTemple_Level_Room_12_Prefab_036c.logic.module.ainb",
        node: "ActorLogicSimpleEnemy",
        orig: "Enemy_IronKnuckle_Silver",
        hashes: &[0x6e0f_7c7c_3a15_93c4],
        ports: &[(0, 0), (3, 1)],
        cut: &[1],
    },
    Rule {
        ainb: "Logic/SpiritTemple_Level_Room_25_Prefab_1804.logic.module.ainb",
        node: "ActorLogicSimpleEnemy",
        orig: "Enemy_IronKnuckle_Silver",
        hashes: &[0xb340_7d11_a768_ae6c],
        ports: &[(0, 0), (3, 1)],
        cut: &[1],
    },
    Rule {
        ainb: "Logic/WaterTemple_Level_Room_00_Prefab_aac3.logic.module.ainb",
        node: "ActorLogicEnemyTektite",
        orig: "Enemy_Tektite_Blue",
        hashes: &[0x5c87_c1f9_45a0_640d, 0xc8f4_42b6_e2c7_60ba],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/WaterTemple_Level_Room_00_Prefab_dec8.logic.module.ainb",
        node: "ActorLogicEnemySpike",
        orig: "Enemy_Spike",
        hashes: &[0x8864_ac67_1064_05dc, 0xa6b0_e038_50e9_ab23],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/WaterTemple_Level_Room_02_Prefab_b51d.logic.module.ainb",
        node: "ActorLogicEnemyShellBlade",
        orig: "Enemy_ShellBlade",
        hashes: &[0xc49f_1804_fd04_2fa4],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/WaterTemple_Level_Room_02_Prefab_b51d.logic.module.ainb",
        node: "ActorLogicEnemySpike",
        orig: "Enemy_Spike",
        hashes: &[0x263b_dbdc_0e80_1b68, 0x5eee_4fec_8794_0cc0, 0xae09_6987_198c_2824],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/WaterTemple_Level_Room_03_Prefab_59e7.logic.module.ainb",
        node: "ActorLogicEnemyShellBlade",
        orig: "Enemy_ShellBlade",
        hashes: &[0x7f30_1d6b_2c32_0293],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/WaterTemple_Level_Room_03_Prefab_dcf1.logic.module.ainb",
        node: "ActorLogicEnemyTektite",
        orig: "Enemy_Tektite_Blue",
        hashes: &[0x22eb_47e3_e821_3c42, 0x9b84_4d11_a387_7578],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/WaterTemple_Level_Room_04_Prefab_fb64.logic.module.ainb",
        node: "ActorLogicEnemyStingerUnderWater",
        orig: "Enemy_Stinger_UnderWater",
        hashes: &[0x437c_50e4_3fde_17d2, 0x4950_a477_5c5e_131d, 0xb75c_ae69_7b18_8ace, 0xbdb6_dc8a_af7b_c395],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/WaterTemple_Level_Room_06_Prefab_4b17.logic.module.ainb",
        node: "ActorLogicEnemyTektite",
        orig: "Enemy_Tektite_Blue",
        hashes: &[
            0x31aa_e5d1_692e_5529,
            0x8439_5868_2589_4188,
            0x8737_6287_b68e_ff0b,
            0xc06b_dc29_5c9c_04ac,
            0xe01e_13b2_d518_bb12,
            0xf7e4_8e7c_a54b_e316,
        ],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/WaterTemple_Level_Room_08_Prefab_31e5.logic.module.ainb",
        node: "ActorLogicEnemyShellBlade",
        orig: "Enemy_ShellBlade",
        hashes: &[0xca0b_6ad1_db9f_a38f, 0xe2d6_5b49_a940_30df, 0xfcf8_5584_4638_dc06],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/WaterTemple_Level_Room_14_Prefab_d46b.logic.module.ainb",
        node: "ActorLogicEnemyStingerUnderWater",
        orig: "Enemy_Stinger_UnderWater",
        hashes: &[
            0x2076_c25e_2dd6_c8dc,
            0x3dae_107c_456e_b5b6,
            0x6bf4_ac4b_4d48_bcb9,
            0x9ffb_e1e3_f2b3_7eb4,
            0xc424_39d5_8130_197c,
        ],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/WaterTemple_Level_Room_17_Prefab_23da.logic.module.ainb",
        node: "ActorLogicEnemyShellBlade",
        orig: "Enemy_ShellBlade",
        hashes: &[0x0beb_15b7_4f00_1bd8, 0x1d7d_f26a_ace5_a364, 0x5b42_7998_b007_b20d],
        ports: &[(0, 0), (3, 1)],
        cut: &[],
    },
    Rule {
        ainb: "Logic/WaterTemple_Level_Room_18_Prefab_944d.logic.module.ainb",
        node: "ActorLogicEnemySpike",
        orig: "Enemy_Spike",
        hashes: &[0x2ee9_779f_4f50_fbb0, 0x6a94_d24e_b4fd_b673, 0x9aad_ac42_596b_8380],
        ports: &[(0, 0), (1, 1)],
        cut: &[],
    },
];

fn remove_bool_in(a: &mut Ainb, i: usize, name: &str) -> Res<bool> {
    let Some(g) = a.find_in(i, BOOL, name) else {
        return Ok(false);
    };
    let o: usize = g * IN_BOOL;
    a.ins[BOOL].drain(o..o + IN_BOOL);
    a.params[i].ioe[BOOL][1] -= 1;
    for j in i + 1..a.params.len() {
        a.params[j].ioe[BOOL][0] -= 1;
    }
    Ok(true)
}

fn set_simple_outs(a: &mut Ainb, i: usize, dead_used: bool, alive_used: bool) {
    let b: usize = a.params[i].ioe[BOOL][2] as usize;
    let old_n: usize = a.params[i].ioe[BOOL][3] as usize;
    let dead: u32 = a.pool.add("Dead") | if dead_used { FLAG_USED } else { 0 };
    let alive: u32 = a.pool.add("Logic_Alive") | if alive_used { FLAG_USED } else { 0 };
    let mut rep: Vec<u8> = Vec::with_capacity(2 * OUT_BOOL);
    rep.extend_from_slice(&dead.to_le_bytes());
    rep.extend_from_slice(&alive.to_le_bytes());
    let o: usize = b * OUT_BOOL;
    a.outs[BOOL].splice(o..o + old_n * OUT_BOOL, rep);
    a.params[i].ioe[BOOL][3] = 2;
    let delta: i32 = 2 - old_n as i32;
    for j in i + 1..a.params.len() {
        let prev: i32 = a.params[j].ioe[BOOL][2] as i32;
        a.params[j].ioe[BOOL][2] = (prev + delta) as u32;
    }
}

fn sub_multi_count(a: &mut Ainb, j: usize, dec: u32) {
    let cur: u32 = u32::from_le_bytes([a.els[j][0x1c], a.els[j][0x1d], a.els[j][0x1e], a.els[j][0x1f]]);
    a.els[j][0x1c..0x20].copy_from_slice(&cur.saturating_sub(dec).to_le_bytes());
}

fn set_plug_src(a: &mut Ainb, j: usize, nm: &str, src: i16) {
    if src < 0 {
        return;
    }
    let off: Option<u32> = a.params[j].plugs.iter().find(|q| a.pool.get(q.b) == Some(nm)).map(|q| q.b);
    if let Some(b) = off {
        for q in &mut a.params[j].plugs {
            if q.b == b {
                q.a = u32::from(src as u16);
                break;
            }
        }
    }
}

fn prune_multi_cuts(a: &mut Ainb, target: i16, cut: &[i16]) -> Res<()> {
    let mut hits: Vec<(usize, usize, String)> = Vec::new();
    for j in 0..a.els.len() {
        for g in a.input_ids(j, BOOL) {
            let Some(x): Option<Input> = a.input(BOOL, g) else {
                continue;
            };
            if x.src <= -100 {
                hits.push((j, g, a.s(x.name).to_string()));
            }
        }
    }
    for (j, g, nm) in hits {
        let Some(x): Option<Input> = a.input(BOOL, g) else {
            continue;
        };
        let base: usize = (-100 - x.src) as usize;
        let cnt: usize = x.plug.max(0) as usize;
        let end: usize = base + cnt;
        if end * MULTI > a.multi.len() {
            return Err(E::Format("ainb: multi index out of range"));
        }
        let mut surv: Vec<[u8; MULTI]> = Vec::with_capacity(cnt);
        for m in base..end {
            let mo: usize = m * MULTI;
            let msrc: i16 = i16::from_le_bytes([a.multi[mo], a.multi[mo + 1]]);
            let mplug: i16 = i16::from_le_bytes([a.multi[mo + 2], a.multi[mo + 3]]);
            if msrc == target && cut.contains(&mplug) {
                continue;
            }
            let rec: [u8; MULTI] = a.multi[mo..mo + MULTI].try_into().map_err(|_| E::Format("ainb: multi record out of range"))?;
            surv.push(rec);
        }
        let rem: usize = surv.len();
        if rem == cnt {
            continue;
        }
        a.multi[base * MULTI..end * MULTI].fill(0);
        let o: usize = g * IN_BOOL;
        if rem == 0 {
            let pa: i16 = a.params[j]
                .plugs
                .iter()
                .find(|q| a.pool.get(q.b) == Some(nm.as_str()))
                .map(|q| q.a as i16)
                .unwrap_or(-1);
            a.ins[BOOL][o + 4..o + 6].copy_from_slice(&pa.to_le_bytes());
            sub_multi_count(a, j, cnt as u32);
            let _ = a.force_bool(j, &nm, false)?;
        } else if rem == 1 {
            let rec: [u8; MULTI] = surv[0];
            let ssrc: i16 = i16::from_le_bytes([rec[0], rec[1]]);
            a.ins[BOOL][o + 4..o + 6].copy_from_slice(&rec[0..2]);
            a.ins[BOOL][o + 6..o + 8].copy_from_slice(&rec[2..4]);
            a.ins[BOOL][o + 8..o + 12].copy_from_slice(&rec[4..8]);
            sub_multi_count(a, j, cnt as u32);
            set_plug_src(a, j, &nm, ssrc);
        } else {
            for (k, rec) in surv.iter().enumerate() {
                let mo: usize = (base + k) * MULTI;
                a.multi[mo..mo + MULTI].copy_from_slice(rec);
            }
            a.ins[BOOL][o + 6..o + 8].copy_from_slice(&(rem as i16).to_le_bytes());
            sub_multi_count(a, j, (cnt - rem) as u32);
            let ssrc: i16 = i16::from_le_bytes([surv[0][0], surv[0][1]]);
            set_plug_src(a, j, &nm, ssrc);
        }
    }
    Ok(())
}

fn simplify_el(a: &mut Ainb, i: usize, ports: &[(i16, i16)], cut: &[i16]) -> Res<()> {
    let target: i16 = i16::try_from(i).map_err(|_| E::Format("ainb: element index out of range"))?;
    if !cut.is_empty() {
        let mut to_cut: Vec<(usize, String)> = Vec::new();
        for j in 0..a.els.len() {
            for g in a.input_ids(j, BOOL) {
                let Some(x): Option<Input> = a.input(BOOL, g) else {
                    continue;
                };
                if x.src == target && cut.contains(&x.plug) {
                    to_cut.push((j, a.s(x.name).to_string()));
                }
            }
        }
        for (j, nm) in to_cut {
            let _ = a.force_bool(j, &nm, false)?;
        }
        prune_multi_cuts(a, target, cut)?;
    }
    let drop_ins: Vec<String> = a
        .input_ids(i, BOOL)
        .into_iter()
        .filter_map(|g| a.input(BOOL, g).map(|x| a.s(x.name).to_string()))
        .filter(|nm| !KEEP_INS.contains(&nm.as_str()))
        .collect();
    for nm in drop_ins {
        let _ = a.force_bool(i, &nm, false)?;
        let _ = remove_bool_in(a, i, &nm)?;
    }
    let off: u32 = a.pool.add(SIMPLE);
    let h: u32 = m32(SIMPLE.as_bytes(), 0);
    a.els[i][8..12].copy_from_slice(&off.to_le_bytes());
    a.els[i][12..16].copy_from_slice(&h.to_le_bytes());
    let total: usize = a.ins[BOOL].len() / IN_BOOL;
    let mut dead_used: bool = false;
    let mut alive_used: bool = false;
    for g in 0..total {
        let Some(x): Option<Input> = a.input(BOOL, g) else {
            continue;
        };
        if x.src == target {
            let next: i16 = ports.iter().find(|&&(f, _)| f == x.plug).map(|&(_, t)| t).unwrap_or(0);
            let o: usize = g * IN_BOOL + 6;
            a.ins[BOOL][o..o + 2].copy_from_slice(&next.to_le_bytes());
            if next == 0 {
                dead_used = true;
            } else if next == 1 {
                alive_used = true;
            }
        } else if x.src <= -100 {
            let base: usize = (-100 - x.src) as usize;
            let cnt: usize = x.plug.max(0) as usize;
            for m in base..base + cnt {
                let mo: usize = m * MULTI;
                if mo + 4 > a.multi.len() {
                    break;
                }
                let msrc: i16 = i16::from_le_bytes([a.multi[mo], a.multi[mo + 1]]);
                if msrc != target {
                    continue;
                }
                let mplug: i16 = i16::from_le_bytes([a.multi[mo + 2], a.multi[mo + 3]]);
                let next: i16 = ports.iter().find(|&&(f, _)| f == mplug).map(|&(_, t)| t).unwrap_or(0);
                a.multi[mo + 2..mo + 4].copy_from_slice(&next.to_le_bytes());
                if next == 0 {
                    dead_used = true;
                } else if next == 1 {
                    alive_used = true;
                }
            }
        }
    }
    set_simple_outs(a, i, dead_used, alive_used);
    Ok(())
}

fn rewrite_rule(raw: &[u8], r: &Rule) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let els: Vec<usize> = a.find_els(r.node);
    if els.is_empty() {
        return Err(E::Msg(format!("swap_miniboss: missing {} in {}", r.node, r.ainb)));
    }
    for i in els {
        simplify_el(&mut a, i, r.ports, r.cut)?;
    }
    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("swap_miniboss: {} audit: {}", r.ainb, bad.join(", "))));
    }
    a.write()
}

fn rule_active(picks: &[Pk], r: &Rule) -> bool {
    picks.iter().any(|p| {
        r.hashes.contains(&p.hash)
            && if p.from.is_empty() { p.to != r.orig } else { p.from != p.to }
    })
}

pub fn fix(rf: &mut Rf, have: Hv, picks: &[Pk]) -> Res<Vec<Ot>> {
    let mut outs: Vec<Ot> = Vec::new();
    for r in RULES {
        if rule_active(picks, r) && have(r.ainb).is_none() {
            let raw: Vec<u8> = rf.read(r.ainb)?;
            let edited: Vec<u8> = rewrite_rule(&raw, r)?;
            outs.push(Ot { path: r.ainb.to_string(), old: raw.len(), new: edited.len(), z: edited });
        }
    }
    Ok(outs)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap as Map, BTreeSet as Set};
    use std::path::PathBuf as PB;

    use super::*;
    use crate::byml::{Byml as By, Node as Nd};
    use crate::difficulty::extras::{files, EXT};
    use crate::enemy_rando::data as ed;
    use crate::placement::hash_of as hof;
    use crate::romfs::Romfs;

    fn romfs() -> Option<Romfs> {
        let p: PB = PB::from(std::env::var("OOTRR_ROMFS").ok()?);
        Romfs::open(&p).ok()
    }

    fn norm_logic(s: &str) -> String {
        let t: &str = s.strip_prefix("Work/").unwrap_or(s);
        let stem: &str = t.rsplit('/').next().unwrap_or(t);
        let file: String = if stem.ends_with(".ainb") {
            stem.to_string()
        } else if let Some(b) = stem.strip_suffix(".ain") {
            format!("{b}.ainb")
        } else {
            format!("{stem}.ainb")
        };
        format!("Logic/{file}")
    }

    fn mc_of(a: &Ainb, j: usize) -> u32 {
        u32::from_le_bytes([a.els[j][0x1c], a.els[j][0x1d], a.els[j][0x1e], a.els[j][0x1f]])
    }

    #[test]
    fn every_miniboss_and_kind_logic_rule_rewrites_and_passes_audit() {
        let Some(rf) = romfs() else {
            return;
        };
        assert_eq!(RULES.len(), 91);
        for r in RULES {
            let raw: Vec<u8> = rf.read(r.ainb).unwrap();
            let orig: Ainb = Ainb::parse(&raw).unwrap();
            assert!(audit(&orig).is_empty(), "{} orig audit", r.ainb);
            let targets: Vec<i16> = orig.find_els(r.node).into_iter().map(|i| i as i16).collect();
            for j in 0..orig.els.len() {
                for g in orig.input_ids(j, BOOL) {
                    let Some(x): Option<Input> = orig.input(BOOL, g) else {
                        continue;
                    };
                    if targets.contains(&x.src) {
                        assert!(
                            r.ports.iter().any(|&(f, t)| f == x.plug && (t == 0 || t == 1)) || r.cut.contains(&x.plug),
                            "{} unmapped direct port {}",
                            r.ainb,
                            x.plug
                        );
                    } else if x.src <= -100 {
                        let base: usize = (-100 - x.src) as usize;
                        let cnt: usize = x.plug.max(0) as usize;
                        for m in base..base + cnt {
                            let mo: usize = m * MULTI;
                            let msrc: i16 = i16::from_le_bytes([orig.multi[mo], orig.multi[mo + 1]]);
                            let mplug: i16 = i16::from_le_bytes([orig.multi[mo + 2], orig.multi[mo + 3]]);
                            if targets.contains(&msrc) {
                                assert!(
                                    r.ports.iter().any(|&(f, t)| f == mplug && (t == 0 || t == 1)) || r.cut.contains(&mplug),
                                    "{} unmapped multi port {}",
                                    r.ainb,
                                    mplug
                                );
                            }
                        }
                    }
                }
            }
            let edited: Vec<u8> = rewrite_rule(&raw, r).unwrap();
            let a: Ainb = Ainb::parse(&edited).unwrap();
            assert!(audit(&a).is_empty(), "{} edited audit", r.ainb);
            assert!(a.find_els(r.node).is_empty(), "{}", r.ainb);
            assert!(!a.find_els(SIMPLE).is_empty(), "{}", r.ainb);
            let total: usize = a.ins[BOOL].len() / IN_BOOL;
            for g in 0..total {
                let Some(x): Option<Input> = a.input(BOOL, g) else {
                    continue;
                };
                if targets.contains(&x.src) {
                    assert!(x.plug == 0 || x.plug == 1, "{} plug {}", r.ainb, x.plug);
                } else if x.src <= -100 {
                    let base: usize = (-100 - x.src) as usize;
                    let cnt: usize = x.plug.max(0) as usize;
                    for m in base..base + cnt {
                        let mo: usize = m * MULTI;
                        let msrc: i16 = i16::from_le_bytes([a.multi[mo], a.multi[mo + 1]]);
                        let mplug: i16 = i16::from_le_bytes([a.multi[mo + 2], a.multi[mo + 3]]);
                        if targets.contains(&msrc) {
                            assert!(mplug == 0 || mplug == 1, "{} multi plug {}", r.ainb, mplug);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn anubis_set_rule_drops_point_symmetry_and_preserves_dead_and_alive() {
        let Some(rf) = romfs() else {
            return;
        };
        let r: &Rule = RULES.iter().find(|r| r.ainb == "Logic/Enemy_Anubis_Set_4d6e.logic.module.ainb").unwrap();
        let raw: Vec<u8> = rf.read(r.ainb).unwrap();
        let orig: Ainb = Ainb::parse(&raw).unwrap();
        let targets: Vec<usize> = orig.find_els(r.node);
        assert!(!targets.is_empty());
        assert!(targets.iter().any(|&i| orig.find_in(i, BOOL, "PointSymmetryMoving").is_some()));
        let edited: Vec<u8> = rewrite_rule(&raw, r).unwrap();
        let a: Ainb = Ainb::parse(&edited).unwrap();
        assert!(audit(&a).is_empty());
        assert!(a.find_els(r.node).is_empty());
        for &i in &targets {
            assert_eq!(a.el_name(i), SIMPLE);
            assert!(a.find_in(i, BOOL, "PointSymmetryMoving").is_none());
            let b: usize = a.params[i].ioe[BOOL][2] as usize;
            let cnt: usize = a.params[i].ioe[BOOL][3] as usize;
            assert_eq!(cnt, 2);
            let o0: u32 = u32::from_le_bytes(a.outs[BOOL][b * OUT_BOOL..b * OUT_BOOL + 4].try_into().unwrap()) & !FLAG_USED;
            let o1: u32 = u32::from_le_bytes(a.outs[BOOL][(b + 1) * OUT_BOOL..(b + 1) * OUT_BOOL + 4].try_into().unwrap()) & !FLAG_USED;
            assert_eq!(a.s(o0), "Dead");
            assert_eq!(a.s(o1), "Logic_Alive");
        }
    }

    #[test]
    fn bool_multi_cut_prunes_d678_e2d1_and_b8e8_preserving_offsets() {
        let Some(rf) = romfs() else {
            return;
        };
        for path in [
            "Logic/ForestTemple_Level_Room_04_Prefab_d678.logic.module.ainb",
            "Logic/ForestTemple_Level_Room_05_Prefab_e2d1.logic.module.ainb",
        ] {
            let r: &Rule = RULES.iter().find(|r| r.ainb == path).unwrap();
            let raw: Vec<u8> = rf.read(path).unwrap();
            let edited: Vec<u8> = rewrite_rule(&raw, r).unwrap();
            let a: Ainb = Ainb::parse(&edited).unwrap();
            assert!(audit(&a).is_empty(), "{path}");
            let g: usize = a.find_in(6, BOOL, "BoolMulti").unwrap();
            let x: Input = a.input(BOOL, g).unwrap();
            assert_eq!(x.src, 5, "{path}");
            assert_eq!(x.plug, 0, "{path}");
            assert_eq!(mc_of(&a, 6), 0, "{path}");
            let b: usize = a.params[3].ioe[BOOL][2] as usize;
            let o0: u32 = u32::from_le_bytes(a.outs[BOOL][b * OUT_BOOL..b * OUT_BOOL + 4].try_into().unwrap());
            let o1: u32 = u32::from_le_bytes(a.outs[BOOL][(b + 1) * OUT_BOOL..(b + 1) * OUT_BOOL + 4].try_into().unwrap());
            assert_eq!(o0 & FLAG_USED, 0, "{path}");
            assert_eq!(o1 & FLAG_USED, 0, "{path}");
        }
        let b8: &Rule = RULES.iter().find(|r| r.ainb == "Logic/Enemy_Guay_NightOnly_b8e8.logic.module.ainb").unwrap();
        let raw_b8: Vec<u8> = rf.read(b8.ainb).unwrap();
        let orig_b8: Ainb = Ainb::parse(&raw_b8).unwrap();
        let tail_before: Vec<u8> = orig_b8.multi[5 * MULTI..7 * MULTI].to_vec();
        let edited_b8: Vec<u8> = rewrite_rule(&raw_b8, b8).unwrap();
        let a: Ainb = Ainb::parse(&edited_b8).unwrap();
        assert!(audit(&a).is_empty());
        let g3: usize = a.find_in(3, BOOL, "BoolMulti").unwrap();
        let x3: Input = a.input(BOOL, g3).unwrap();
        assert_eq!(x3.src, -102);
        assert_eq!(x3.plug, 2);
        assert_eq!(mc_of(&a, 3), 2);
        let e0: (i16, i16) = (i16::from_le_bytes([a.multi[16], a.multi[17]]), i16::from_le_bytes([a.multi[18], a.multi[19]]));
        let e1: (i16, i16) = (i16::from_le_bytes([a.multi[24], a.multi[25]]), i16::from_le_bytes([a.multi[26], a.multi[27]]));
        assert_eq!(e0, (1, 0));
        assert_eq!(e1, (0, 1));
        let g6: usize = a.find_in(6, BOOL, "BoolMulti").unwrap();
        let x6: Input = a.input(BOOL, g6).unwrap();
        assert_eq!(x6.src, -105);
        assert_eq!(x6.plug, 2);
        assert_eq!(a.multi[5 * MULTI..7 * MULTI], tail_before);
        let b0: usize = a.params[0].ioe[BOOL][2] as usize;
        let o0: u32 = u32::from_le_bytes(a.outs[BOOL][b0 * OUT_BOOL..b0 * OUT_BOOL + 4].try_into().unwrap());
        let o1: u32 = u32::from_le_bytes(a.outs[BOOL][(b0 + 1) * OUT_BOOL..(b0 + 1) * OUT_BOOL + 4].try_into().unwrap());
        assert_eq!(o0 & FLAG_USED, 0);
        assert_ne!(o1 & FLAG_USED, 0);
    }

    #[test]
    fn bool_multi_cut_zero_survivors_forces_false_and_passes_audit() {
        let Some(rf) = romfs() else {
            return;
        };
        let path: &str = "Logic/ForestTemple_Level_Room_04_Prefab_d678.logic.module.ainb";
        let raw: Vec<u8> = rf.read(path).unwrap();
        let mut a: Ainb = Ainb::parse(&raw).unwrap();
        a.multi[0..2].copy_from_slice(&3i16.to_le_bytes());
        a.multi[2..4].copy_from_slice(&2i16.to_le_bytes());
        simplify_el(&mut a, 3, &[(0, 0), (4, 1)], &[2]).unwrap();
        assert!(audit(&a).is_empty());
        let written: Vec<u8> = a.write().unwrap();
        let reparsed: Ainb = Ainb::parse(&written).unwrap();
        assert!(audit(&reparsed).is_empty());
        let g: usize = reparsed.find_in(6, BOOL, "BoolMulti").unwrap();
        let x: Input = reparsed.input(BOOL, g).unwrap();
        assert_eq!(x.src, -1);
        assert_eq!(x.val, [0; 4]);
        assert_eq!(mc_of(&reparsed, 6), 0);
        assert!(reparsed.params[6].group(0).is_empty());
    }

    #[test]
    fn every_swappable_non_simple_placement_in_romfs_is_ruled_and_default_is_empty() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let d: &ed::Data = ed::data().unwrap();
        let by_h: Map<u64, &ed::Placement> = d.placements.iter().filter_map(|p| p.hash.map(|h| (h, p))).collect();
        let bcetts: Vec<String> = files(&mut rf)
            .unwrap()
            .into_iter()
            .filter(|f| f.starts_with("Banc/") && f.ends_with(EXT))
            .collect();
        let mut ainbs: Map<String, Ainb> = Map::new();
        for f in bcetts {
            let y: By = rf.read_byml(&f).unwrap();
            let acts: Set<u64> = y.root.get("Actors").and_then(|v| v.as_arr()).unwrap_or(&[]).iter().filter_map(hof).collect();
            let groups: &[Nd] = y.root.get("AiGroups").and_then(|v| v.as_arr()).unwrap_or(&[]);
            for ag in groups {
                let Some(raw_logic) = ag.get("Logic").and_then(|v| v.as_str()) else {
                    continue;
                };
                let root: String = norm_logic(raw_logic);
                let refs: &[Nd] = ag.get("References").and_then(|v| v.as_arr()).unwrap_or(&[]);
                let prefixes: Vec<(String, String)> = refs
                    .iter()
                    .filter_map(|r| {
                        let lg: &str = r.get("Logic").and_then(|v| v.as_str())?;
                        let p: &str = r.get("Path").and_then(|v| v.as_str())?;
                        p.strip_suffix("/AiGroup").map(|pref| (pref.to_string(), norm_logic(lg)))
                    })
                    .collect();
                for r in refs {
                    let Some(Nd::U64(h)) = r.get("Reference") else {
                        continue;
                    };
                    let Some(pl) = by_h.get(h) else {
                        continue;
                    };
                    if !acts.contains(h) || !pl.can_be_swapped {
                        continue;
                    }
                    let path_opt: Option<&str> = r.get("Path").and_then(|v| v.as_str());
                    let id_opt: Option<&str> = r.get("Id").and_then(|v| v.as_str());
                    let mut best_pref: &str = "";
                    let mut lg: &str = &root;
                    if let Some(p) = path_opt {
                        for (pref, child) in &prefixes {
                            if p.starts_with(&format!("{pref}/")) && pref.len() > best_pref.len() {
                                best_pref = pref;
                                lg = child;
                            }
                        }
                    }
                    let leaf: Option<&str> = path_opt.map(|p| {
                        if best_pref.is_empty() {
                            p
                        } else {
                            &p[best_pref.len() + 1..]
                        }
                    });
                    if !ainbs.contains_key(lg) {
                        let raw: Vec<u8> = rf.read(lg).unwrap();
                        ainbs.insert(lg.to_string(), Ainb::parse(&raw).unwrap());
                    }
                    let a: &Ainb = &ainbs[lg];
                    let el_idx: usize = (0..a.els.len())
                        .find(|&i| {
                            let inst: Option<&str> = a.prop_str(i, "InstanceName");
                            (leaf.is_some() && inst == leaf) || (id_opt.is_some() && inst == id_opt)
                        })
                        .unwrap();
                    let cls: &str = a.el_name(el_idx);
                    if cls != SIMPLE {
                        assert!(
                            RULES.iter().any(|rule| rule.ainb == lg && rule.node == cls && rule.hashes.contains(h)),
                            "un-ruled swappable {} ({cls}) {h:016x} in {lg}",
                            pl.id
                        );
                    }
                }
            }
        }
        let c5fb: &Rule = RULES
            .iter()
            .find(|r| r.ainb == "Logic/BottomOfTheWell_Level_Room_03Prefab_c5fb.logic.module.ainb")
            .unwrap();
        assert_eq!(c5fb.node, "ActorLogicEnemyKeese");
        assert!(RULES.iter().all(|r| r.ainb != c5fb.ainb || r.node == "ActorLogicEnemyKeese"));
        for h in c5fb.hashes {
            let pl: &ed::Placement = by_h[h];
            assert_eq!(pl.kind, "Enemy_Keese");
            assert!(pl.can_be_swapped);
        }
        let none = |_: &str| -> Option<Vec<u8>> { None };
        assert!(fix(&mut rf, &none, &[]).unwrap().is_empty());
        let stay: Vec<Pk> = RULES
            .iter()
            .flat_map(|r| r.hashes.iter())
            .filter_map(|h| {
                let pl: &ed::Placement = by_h.get(h)?;
                Some(Pk {
                    id: pl.id.clone(),
                    map: pl.map.clone(),
                    hash: *h,
                    from: pl.kind.clone(),
                    to: pl.kind.clone(),
                })
            })
            .collect();
        assert!(fix(&mut rf, &none, &stay).unwrap().is_empty());
    }
}
