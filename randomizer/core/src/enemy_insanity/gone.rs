use crate::enemy_rando::data::Placement as Pl;

pub const STEERED: &str = "not steered by its own logic group alone";
pub const DUNGEON_STEERED: &str = "in a dungeon room and steered by a vanilla logic group";
pub const WATER_STEERED: &str = "steered by the Lake Hylia Water Temple prefab logic group";

pub const GONE: [(&str, u64, &str); 18] = [
    ("Fire Temple Narrow Path Room Enemy 1", 0x460cfbb46eea7096, STEERED),
    ("Fire Temple Narrow Path Room Enemy 2", 0x9f0e0fef7795076f, STEERED),
    ("Fire Temple Narrow Path Room Enemy 3", 0x6c99489c06ac01b2, STEERED),
    ("Fire Temple Narrow Path Room Enemy 4", 0x183abc158edb3a84, STEERED),
    ("Fire Temple Narrow Path Room Enemy 5", 0xd83f3a9604aad4aa, STEERED),
    ("Fire Temple Narrow Path Room Enemy 6", 0x01c3318694586f9c, STEERED),
    ("Fire Temple Narrow Path Room Enemy 7", 0x033a297f54acf7ed, STEERED),
    ("Fire Temple Narrow Path Room Enemy 8", 0x34ca8b61e979579b, STEERED),
    ("Fire Temple Narrow Path Room Enemy 9", 0xdcbcfa1cf4cf712a, STEERED),
    ("Sacred Forest Meadow Enemy 1", 0xfd28f541e45d1407, STEERED),
    ("Sacred Forest Meadow Enemy 3", 0x10a52589516ead3b, STEERED),
    ("Sacred Forest Meadow Enemy 4", 0x382a1526c27a22a5, STEERED),
    ("Sacred Forest Meadow Enemy 5", 0xa1c69c80db0ff055, STEERED),
    ("Sacred Forest Meadow Enemy 6", 0x4cd1a6a866b41ca8, STEERED),
    ("Hideout 1 Torch Jail Enemy 1", 0xc3a2509caa6a291a, STEERED),
    ("Lake Hylia Enemy 4", 0xd5555b0a82d30da1, WATER_STEERED),
    ("Lake Hylia Enemy 5", 0xc88c12e00f433fa4, WATER_STEERED),
    ("Lake Hylia Enemy 6", 0x5dcd510b2d0237a3, WATER_STEERED),
];

pub const DUNGEON_GONE: [(Option<&str>, u64, &str); 203] = [
    (Some("Bottom of the Well Main Area Enemy 5"), 0x6f884669d4775aa9, DUNGEON_STEERED),
    (Some("Bottom of the Well Behind Locked Doors Enemy 1"), 0x567c65bed3f241c5, DUNGEON_STEERED),
    (Some("Bottom of the Well Behind Locked Doors Enemy 2"), 0x5db2353b1404ca4e, DUNGEON_STEERED),
    (Some("Bottom of the Well Main Area Enemy 2"), 0xb6f3d31562590b92, DUNGEON_STEERED),
    (Some("Bottom of the Well Main Area Enemy 1"), 0xc1de10fac4d9d93a, DUNGEON_STEERED),
    (None, 0x95c6281cedf26cef, DUNGEON_STEERED),
    (Some("Fire Temple Big Lava Room Enemy 6"), 0x04c8be0e59759e82, DUNGEON_STEERED),
    (Some("Fire Temple Big Lava Room Enemy 3"), 0x1edb52d2a5974bc2, DUNGEON_STEERED),
    (Some("Fire Temple Big Lava Room Enemy 4"), 0x5ffa4b998917341f, DUNGEON_STEERED),
    (Some("Fire Temple Big Lava Room Enemy 7"), 0x7c3712d7f06df159, DUNGEON_STEERED),
    (Some("Fire Temple Lower Locked Door Enemy 7"), 0x8e70305d9a6ba3b5, DUNGEON_STEERED),
    (Some("Fire Temple Big Lava Room Enemy 2"), 0x93b56df108fd332a, DUNGEON_STEERED),
    (Some("Fire Temple Big Lava Room Enemy 1"), 0x958a8b8637fe499a, DUNGEON_STEERED),
    (Some("Fire Temple Big Lava Room Enemy 5"), 0xebba675ba3253e6f, DUNGEON_STEERED),
    (Some("Fire Temple Boulder Maze Upper Enemy 2"), 0x6a372fa5317e633f, DUNGEON_STEERED),
    (Some("Fire Temple Boulder Maze Upper Enemy 3"), 0x8d321a438fafb3d9, DUNGEON_STEERED),
    (None, 0x9effe2166a308420, DUNGEON_STEERED),
    (Some("Fire Temple Boulder Maze Upper Enemy 4"), 0xa0091eecc6f34d37, DUNGEON_STEERED),
    (Some("Fire Temple Flame Maze Far Side Enemy 2"), 0x1e4e5cf310db1ee9, DUNGEON_STEERED),
    (Some("Fire Temple Flame Maze Far Side Enemy 1"), 0x6dae0d4af9be8313, DUNGEON_STEERED),
    (Some("Fire Temple Upper Enemy 2"), 0xfde53852359715f1, DUNGEON_STEERED),
    (Some("Fire Temple Lower Locked Door Enemy 4"), 0x524d8f690c11944a, DUNGEON_STEERED),
    (Some("Fire Temple Lower Locked Door Enemy 2"), 0x7955892af6fcf0a2, DUNGEON_STEERED),
    (Some("Fire Temple Lower Locked Door Enemy 6"), 0x8515bd766b65e010, DUNGEON_STEERED),
    (Some("Fire Temple Lower Locked Door Enemy 1"), 0xa36a08d01e93953c, DUNGEON_STEERED),
    (Some("Fire Temple Lower Locked Door Enemy 3"), 0xf8119818b5e22a95, DUNGEON_STEERED),
    (Some("Fire Temple Lower Locked Door Enemy 5"), 0xfc367bdaeb7524ef, DUNGEON_STEERED),
    (None, 0xcf7a5b1251302066, DUNGEON_STEERED),
    (None, 0xebc4852cbd574191, DUNGEON_STEERED),
    (Some("Forest Temple Lobby Enemy 2"), 0x2935610ab0d35d54, DUNGEON_STEERED),
    (Some("Forest Temple Lobby Enemy 1"), 0x53ee737d6fe0ba0d, DUNGEON_STEERED),
    (Some("Forest Temple Lobby Enemy 4"), 0xa84ceafe8e13b3ca, DUNGEON_STEERED),
    (Some("Forest Temple Lobby Enemy 3"), 0xe041004b400a75a7, DUNGEON_STEERED),
    (None, 0xb50e822300d3d562, DUNGEON_STEERED),
    (Some("Forest Temple Block Push Room Enemy 4"), 0x83f6b86e8f4f6d29, DUNGEON_STEERED),
    (Some("Forest Temple Bow Region Enemy 6"), 0x551f0ba3582714ea, DUNGEON_STEERED),
    (Some("Forest Temple Bow Region Enemy 5"), 0xd8eddfbe6a1d8c7b, DUNGEON_STEERED),
    (None, 0x378cb8ec782efb03, DUNGEON_STEERED),
    (Some("Gerudo Training Ground Lobby Enemy 1"), 0x616fc451aa0773c2, DUNGEON_STEERED),
    (Some("Gerudo Training Ground Lobby Enemy 2"), 0xaa5bb8f42e25b8ef, DUNGEON_STEERED),
    (Some("Gerudo Training Ground Lobby Enemy 3"), 0xae9492a5cba255ac, DUNGEON_STEERED),
    (Some("Gerudo Training Ground Lobby Enemy 4"), 0xfc0e11f3bbc80a83, DUNGEON_STEERED),
    (Some("Gerudo Training Ground Heavy Block Room Enemy 3"), 0x179c11d66d11584d, DUNGEON_STEERED),
    (Some("Gerudo Training Ground Heavy Block Room Enemy 1"), 0x4701ac950da685ba, DUNGEON_STEERED),
    (Some("Gerudo Training Ground Heavy Block Room Enemy 7"), 0x5c68565daaa00f8f, DUNGEON_STEERED),
    (Some("Gerudo Training Ground Heavy Block Room Enemy 5"), 0x75ea604bc3edb8b3, DUNGEON_STEERED),
    (Some("Gerudo Training Ground Heavy Block Room Enemy 6"), 0x7c4da02c124c27df, DUNGEON_STEERED),
    (Some("Gerudo Training Ground Heavy Block Room Enemy 2"), 0x885322e72c3749e9, DUNGEON_STEERED),
    (Some("Gerudo Training Ground Heavy Block Room Enemy 4"), 0xeb851e9f9e513d1a, DUNGEON_STEERED),
    (Some("Gerudo Training Ground Heavy Block Room Enemy 8"), 0xeeec48c556250c8d, DUNGEON_STEERED),
    (Some("Gerudo Training Ground Hammer Room Enemy 2"), 0x5dc030aa22a9ffa0, DUNGEON_STEERED),
    (None, 0xabf57f930bd44998, DUNGEON_STEERED),
    (Some("Gerudo Training Ground Hammer Room Enemy 1"), 0xc163e64f2d60393b, DUNGEON_STEERED),
    (None, 0xebd23f380f965bb7, DUNGEON_STEERED),
    (Some("Gerudo Training Ground Lava Room Front Enemy 1"), 0x1d1371e6262c5131, DUNGEON_STEERED),
    (Some("Gerudo Training Ground Lobby Enemy 6"), 0x27cbb357d566f0a0, DUNGEON_STEERED),
    (Some("Gerudo Training Ground Lobby Enemy 7"), 0xa6aa0af23fc39f5a, DUNGEON_STEERED),
    (Some("Gerudo Training Ground Lobby Enemy 5"), 0xad051e44b41ff806, DUNGEON_STEERED),
    (None, 0x411d64312650d522, DUNGEON_STEERED),
    (None, 0xc5a683a08b56c83b, DUNGEON_STEERED),
    (Some("Gerudo Training Ground Like Like Room Enemy 2"), 0x04395edbb6af96a9, DUNGEON_STEERED),
    (Some("Gerudo Training Ground Like Like Room Enemy 1"), 0xaa2d82a821884e6e, DUNGEON_STEERED),
    (Some("Gerudo Training Ground Like Like Room Enemy 3"), 0xdfee12fb90c7343a, DUNGEON_STEERED),
    (Some("Ice Cavern Beginning Enemy 1"), 0x0d91c16e19a8d11e, DUNGEON_STEERED),
    (Some("Ice Cavern Beginning Enemy 2"), 0x3c5e8c2264345204, DUNGEON_STEERED),
    (Some("Ice Cavern Beginning Enemy 3"), 0x7e9ca9e397557518, DUNGEON_STEERED),
    (Some("Ice Cavern Map Room Enemy 2"), 0x3a360108e928bad9, DUNGEON_STEERED),
    (Some("Ice Cavern Map Room Enemy 1"), 0xd47a68d068915ddb, DUNGEON_STEERED),
    (Some("Ice Cavern Map Room Enemy 4"), 0xea66f974ac4befe9, DUNGEON_STEERED),
    (Some("Ganons Castle Forest Trial Enemy 1"), 0x57232133bebcbd40, DUNGEON_STEERED),
    (Some("Ganons Castle Forest Trial Enemy 2"), 0xd8a6681ce4c4b4ea, DUNGEON_STEERED),
    (None, 0x694c99ecf4c1e44d, DUNGEON_STEERED),
    (Some("Ganons Castle Light Trial Enemy 1"), 0x25df4046561d2f54, DUNGEON_STEERED),
    (Some("Ganons Castle Light Trial Enemy 3"), 0x6c076e3bb1614d72, DUNGEON_STEERED),
    (Some("Ganons Castle Light Trial Enemy 2"), 0x732049a8a14ceb24, DUNGEON_STEERED),
    (Some("Ganons Castle Light Trial Enemy 4"), 0xb846716cb9424adf, DUNGEON_STEERED),
    (Some("Ganons Castle Light Trial Boulder Room Enemy 1"), 0x74264ead447a2fcf, DUNGEON_STEERED),
    (Some("Ganons Castle Spirit Trial Second Room Front Enemy 2"), 0x16ad0a48fa885da2, DUNGEON_STEERED),
    (Some("Ganons Castle Spirit Trial Second Room Front Enemy 1"), 0x2dbdca0357821c33, DUNGEON_STEERED),
    (Some("Ganons Castle Tower Enemy 5"), 0x7630f82c1de2b52e, DUNGEON_STEERED),
    (Some("Ganons Castle Tower Enemy 6"), 0xf4fa6f881116cdf3, DUNGEON_STEERED),
    (Some("Ganons Castle Tower Enemy 4"), 0x42e984907f639cad, DUNGEON_STEERED),
    (Some("Ganons Castle Tower Enemy 3"), 0x667f356682c6155a, DUNGEON_STEERED),
    (Some("Ganons Castle Tower Enemy 1"), 0x489228920fa0060b, DUNGEON_STEERED),
    (Some("Ganons Castle Tower Enemy 2"), 0x6b81391bef01efe8, DUNGEON_STEERED),
    (Some("Jabu Jabus Belly Depths Enemy 1"), 0xf870a1844704f953, DUNGEON_STEERED),
    (None, 0x3810f14b8e15a6c1, DUNGEON_STEERED),
    (None, 0x472e145ca0c9f529, DUNGEON_STEERED),
    (None, 0xc496d4373a9d7f3e, DUNGEON_STEERED),
    (None, 0xe654ab3bfc05c0d9, DUNGEON_STEERED),
    (Some("Jabu Jabus Belly Main Enemy 2"), 0x2e34efb745d49505, DUNGEON_STEERED),
    (Some("Jabu Jabus Belly Main Enemy 3"), 0x3725aa60dde551a6, DUNGEON_STEERED),
    (Some("Jabu Jabus Belly Main Enemy 1"), 0x61128541d15e99d4, DUNGEON_STEERED),
    (Some("Jabu Jabus Belly Main Enemy 5"), 0xf991e1c978ab4c95, DUNGEON_STEERED),
    (Some("Jabu Jabus Belly Depths Enemy 5"), 0x21fcd12aca67cc22, DUNGEON_STEERED),
    (None, 0x33edf14d7e19adc1, DUNGEON_STEERED),
    (None, 0x3716f5d5afc4aee3, DUNGEON_STEERED),
    (Some("Jabu Jabus Belly Depths Enemy 3"), 0x3fd610e2262b5ab9, DUNGEON_STEERED),
    (None, 0x42633b45e3e539be, DUNGEON_STEERED),
    (None, 0x6793e7a54ec99307, DUNGEON_STEERED),
    (None, 0xb4b11a85bb200f01, DUNGEON_STEERED),
    (Some("Jabu Jabus Belly Depths Enemy 4"), 0xcdaa8e29999a2b15, DUNGEON_STEERED),
    (Some("Jabu Jabus Belly Depths Enemy 6"), 0xf1f846db3b3ddf73, DUNGEON_STEERED),
    (None, 0x0293d137329d8d91, DUNGEON_STEERED),
    (None, 0x25e1714259d371a1, DUNGEON_STEERED),
    (Some("Deku Tree Lobby Enemy 2"), 0xe098f6643e3f6005, DUNGEON_STEERED),
    (Some("Deku Tree Basement Water Room Enemy 4"), 0x68fc4b31150a5f3d, DUNGEON_STEERED),
    (Some("Shadow Temple Beginning Enemy 1"), 0x983ab12768dcdc34, DUNGEON_STEERED),
    (Some("Shadow Temple Beginning Enemy 4"), 0x1eb355d5ec718e75, DUNGEON_STEERED),
    (Some("Shadow Temple Beginning Enemy 3"), 0x72ae1363f5f734fa, DUNGEON_STEERED),
    (Some("Shadow Temple Beginning Enemy 2"), 0xfe14030826f02f2e, DUNGEON_STEERED),
    (None, 0x0804b2459cc25fd9, DUNGEON_STEERED),
    (None, 0x24dad098801ca2cb, DUNGEON_STEERED),
    (None, 0x3917ee828d1c3f45, DUNGEON_STEERED),
    (None, 0x3c4a91ddcb66579a, DUNGEON_STEERED),
    (None, 0x435e9e950cbb2c5d, DUNGEON_STEERED),
    (None, 0x4d9d48a7207fdd11, DUNGEON_STEERED),
    (None, 0xd7f00dd8bc0320d6, DUNGEON_STEERED),
    (Some("Shadow Temple Huge Pit Enemy 2"), 0x1c2e21b8307eaa25, DUNGEON_STEERED),
    (Some("Shadow Temple Huge Pit Enemy 5"), 0xb8f919610656d262, DUNGEON_STEERED),
    (Some("Shadow Temple Huge Pit Enemy 3"), 0xd6936c470ce10426, DUNGEON_STEERED),
    (Some("Shadow Temple Huge Pit Enemy 4"), 0xe054114ca68f1a49, DUNGEON_STEERED),
    (Some("Shadow Temple Wind Tunnel Enemy 1"), 0x08ba8b12d7df10cb, DUNGEON_STEERED),
    (Some("Shadow Temple Wind Tunnel Enemy 2"), 0x440a59367dbd98d3, DUNGEON_STEERED),
    (Some("Shadow Temple Beyond Boat Enemy 4"), 0x2cc20d41f844420e, DUNGEON_STEERED),
    (Some("Shadow Temple Beyond Boat Enemy 1"), 0x4461679699662532, DUNGEON_STEERED),
    (Some("Shadow Temple Beyond Boat Enemy 3"), 0x94218796c2fd990e, DUNGEON_STEERED),
    (Some("Spirit Temple Lobby Enemy 4"), 0x0dd2a1950388164c, DUNGEON_STEERED),
    (Some("Spirit Temple Lobby Enemy 1"), 0xaebf6a6bacaad2bd, DUNGEON_STEERED),
    (Some("Spirit Temple Lobby Enemy 2"), 0xb3c932fa61b390d5, DUNGEON_STEERED),
    (Some("Spirit Temple Lobby Enemy 3"), 0xd6a640e6a41d6bfd, DUNGEON_STEERED),
    (Some("Child Spirit Temple Beyond Metal Bridges Enemy 1"), 0x0607908c0bc81f0b, DUNGEON_STEERED),
    (Some("Child Spirit Temple Beyond Metal Bridges Enemy 2"), 0x3012e6a831bf64c5, DUNGEON_STEERED),
    (Some("Child Spirit Temple Climb Enemy 1"), 0xf4f91977565ab5eb, DUNGEON_STEERED),
    (None, 0x389383ad24e87fd3, DUNGEON_STEERED),
    (Some("Spirit Temple Central Chamber Enemy 1"), 0x6e0f7c7c3a1593c4, DUNGEON_STEERED),
    (Some("Spirit Temple Big Mirror Room Enemy 4"), 0x2e279eee0a13b00e, DUNGEON_STEERED),
    (Some("Spirit Temple Big Mirror Room Enemy 2"), 0x3c0bd0ceb317f85f, DUNGEON_STEERED),
    (Some("Spirit Temple Big Mirror Room Enemy 1"), 0x5174887cd7ad9d36, DUNGEON_STEERED),
    (Some("Spirit Temple Big Mirror Room Enemy 3"), 0x7630d0667c3004c9, DUNGEON_STEERED),
    (None, 0x5c87c1f945a0640d, DUNGEON_STEERED),
    (None, 0xc8f442b6e2c760ba, DUNGEON_STEERED),
    (None, 0x22eb47e3e8213c42, DUNGEON_STEERED),
    (None, 0x7f301d6b2c320293, DUNGEON_STEERED),
    (None, 0x9b844d11a3877578, DUNGEON_STEERED),
    (None, 0x31aae5d1692e5529, DUNGEON_STEERED),
    (None, 0x87376287b68eff0b, DUNGEON_STEERED),
    (None, 0xc06bdc295c9c04ac, DUNGEON_STEERED),
    (None, 0xca0b6ad1db9fa38f, DUNGEON_STEERED),
    (None, 0xe2d65b49a94030df, DUNGEON_STEERED),
    (None, 0xfcf855844638dc06, DUNGEON_STEERED),
    (None, 0x2076c25e2dd6c8dc, DUNGEON_STEERED),
    (None, 0x3dae107c456eb5b6, DUNGEON_STEERED),
    (None, 0x6bf4ac4b4d48bcb9, DUNGEON_STEERED),
    (None, 0x9ffbe1e3f2b37eb4, DUNGEON_STEERED),
    (None, 0xc42439d58130197c, DUNGEON_STEERED),
    (Some("Water Temple Lowered Water Levels Enemy 2"), 0x2ee9779f4f50fbb0, DUNGEON_STEERED),
    (Some("Water Temple Lowered Water Levels Enemy 3"), 0x6a94d24eb4fdb673, DUNGEON_STEERED),
    (Some("Water Temple Lowered Water Levels Enemy 1"), 0x9aadac42596b8380, DUNGEON_STEERED),
    (None, 0x0beb15b74f001bd8, DUNGEON_STEERED),
    (None, 0x1d7df26aace5a364, DUNGEON_STEERED),
    (None, 0x5b427998b007b20d, DUNGEON_STEERED),
    (None, 0xf4abfb38bdc1276c, DUNGEON_STEERED),
    (None, 0xeb8b927a5e5f64dc, DUNGEON_STEERED),
    (None, 0xd43b64999c272d7c, DUNGEON_STEERED),
    (None, 0x44eb37ba382b8ae4, DUNGEON_STEERED),
    (None, 0x89d12a793161fad6, DUNGEON_STEERED),
    (None, 0x46069de2f9bb0e9d, DUNGEON_STEERED),
    (None, 0x5b4d7f534d24e364, DUNGEON_STEERED),
    (None, 0x91c06a6b04b00c21, DUNGEON_STEERED),
    (None, 0xd38e5ac16ec2ed55, DUNGEON_STEERED),
    (None, 0x2aa8fc48ece957a6, DUNGEON_STEERED),
    (None, 0x97d9c3440aa2be78, DUNGEON_STEERED),
    (None, 0x88469fe528b25caa, DUNGEON_STEERED),
    (None, 0xbf6ed8c39727dd1e, DUNGEON_STEERED),
    (None, 0xd2fe436ae8776181, DUNGEON_STEERED),
    (None, 0x1d1ad5c1dc838b3d, DUNGEON_STEERED),
    (None, 0x602182eceb4277a0, DUNGEON_STEERED),
    (None, 0xafea6c78fd74fbdb, DUNGEON_STEERED),
    (None, 0xd182cfa4dd559382, DUNGEON_STEERED),
    (None, 0xb3407d11a768ae6c, DUNGEON_STEERED),
    (None, 0x25f50c4d797941fb, DUNGEON_STEERED),
    (None, 0x717c39ffe1c157df, DUNGEON_STEERED),
    (None, 0x0df91796e703e5bb, DUNGEON_STEERED),
    (None, 0xb68918270fba1e4a, DUNGEON_STEERED),
    (None, 0x8864ac67106405dc, DUNGEON_STEERED),
    (None, 0xa6b0e03850e9ab23, DUNGEON_STEERED),
    (None, 0x263bdbdc0e801b68, DUNGEON_STEERED),
    (None, 0x5eee4fec87940cc0, DUNGEON_STEERED),
    (None, 0xae096987198c2824, DUNGEON_STEERED),
    (None, 0xc49f1804fd042fa4, DUNGEON_STEERED),
    (None, 0x437c50e43fde17d2, DUNGEON_STEERED),
    (None, 0x4950a4775c5e131d, DUNGEON_STEERED),
    (None, 0xb75cae697b188ace, DUNGEON_STEERED),
    (None, 0xbdb6dc8aaf7bc395, DUNGEON_STEERED),
    (None, 0x8439586825894188, DUNGEON_STEERED),
    (None, 0xe01e13b2d518bb12, DUNGEON_STEERED),
    (None, 0xf7e48e7ca54be316, DUNGEON_STEERED),
    (None, 0xaddb2f749646fa73, DUNGEON_STEERED),
    (None, 0xbb20b521e933092a, DUNGEON_STEERED),
    (None, 0xad38cd0218194092, DUNGEON_STEERED),
    (None, 0xe793836a093ced12, DUNGEON_STEERED),
    (None, 0x0eaabfaae361b8c5, DUNGEON_STEERED),
];

pub fn reason(name: &str) -> Option<&'static str> {
    GONE.iter().find(|g| g.0 == name).map(|g| g.2).or_else(|| DUNGEON_GONE.iter().find(|g| g.0 == Some(name)).map(|g| g.2))
}

pub fn reason_hash(h: u64) -> Option<&'static str> {
    GONE.iter().find(|g| g.1 == h).map(|g| g.2).or_else(|| DUNGEON_GONE.iter().find(|g| g.1 == h).map(|g| g.2))
}

pub fn reason_of(p: &Pl) -> Option<&'static str> {
    p.drop.as_deref().and_then(reason).or_else(|| p.hash.and_then(reason_hash))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet as BS;

    use super::*;
    use crate::enemy_rando::data::{data, Data, Placement};

    #[test]
    fn the_listed_hashes_belong_to_the_listed_placements() {
        let d: &Data = data().unwrap();
        let mut seen: BS<u64> = BS::new();
        for (n, h, _) in GONE {
            assert!(seen.insert(h), "{n}");
            let hits: Vec<&Placement> = d.placements.iter().filter(|p| p.drop.as_deref() == Some(n)).collect();
            assert_eq!(hits.len(), 1, "{n}");
            assert_eq!(hits[0].hash, Some(h), "{n}");
        }
        for (n, h, r) in DUNGEON_GONE {
            assert!(seen.insert(h), "{h:016x}");
            assert_eq!(r, DUNGEON_STEERED);
            let hits: Vec<&Placement> = d.placements.iter().filter(|p| p.hash == Some(h)).collect();
            assert_eq!(hits.len(), 1, "{h:016x}");
            assert_eq!(hits[0].drop.as_deref(), n, "{h:016x}");
            assert!(hits[0].room.is_some() && hits[0].can_be_swapped, "{h:016x}");
        }
    }

    #[test]
    fn a_listed_name_has_its_reason_and_another_has_none() {
        assert_eq!(reason("Sacred Forest Meadow Enemy 1"), Some(STEERED));
        assert_eq!(reason("Sacred Forest Meadow Enemy 2"), None);
        assert_eq!(reason("Bottom of the Well Main Area Enemy 5"), Some(DUNGEON_STEERED));
        assert_eq!(reason_hash(0x95c6281cedf26cef), Some(DUNGEON_STEERED));
        assert_eq!(reason_hash(0), None);
    }
}
