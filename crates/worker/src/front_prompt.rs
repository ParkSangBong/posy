//! 정면 사진에 줄 글. 앞부분은 어떤 꽃다발인지 설명하는 문장이고, 뒤에는 꽃 한 송이마다의 자리 표가 붙는다.
//! 문장 속 이름표(`<rose_1>`)와 자리 표의 id가 하나씩 이어져서, AI가 어느 꽃을 어디에 그릴지 안다.
//! 문장은 데스크톱 시험에서 고른 것이다(ADR-0025). 낱말 하나로 송이 수가 달라지니 고치면 다시 시험한다.

use std::collections::BTreeMap;

use bouquet_core::areas::{Area, Areas};
use bouquet_core::form::Form;
use bouquet_core::rng::Rng;
use serde_json::Value;

use crate::job::{Job, JobFlower};
use crate::prompt::{join_and, plural};

/// 첫 문장에 적는 필름. 실제 필름 이름을 적으면 그림자와 종이 주름이 살아난다. "밝고 화사하게, 맑고 또렷한 색으로"라고 적던 때는
/// 빛이 너무 고르고 꽃잎이 매끈해서 그림처럼 보였다. 필름 이름만 적으면 방이 어두워져서 환한 낮이라고 함께 적는다(ADR-0027)
const FILM: &str =
    "shot in bright daylight on Kodak Portra 400 film with natural grain and warm organic colors";

/// 정면 사진에 줄 글 전체. `seed`는 빛과, 가운데 꽃들이 보는 쪽을 고르는 데 쓴다
pub fn front_prompt(job: &Job, areas: &Areas, seed: u32) -> String {
    let mut rng = Rng::new(u64::from(seed));
    let (paper, ribbon) =
        wrap(&job.input.wrapping).unwrap_or((job.wrapping_en.as_str(), "cream satin ribbon"));
    let mut table = vec![entry(
        "paper_1",
        areas.paper,
        &format!(
            "thin {paper}, crumpled by hand, with many small wrinkles, finger dents and sharp fold lines, daylight \
             shining through it in places, edges cut unevenly"
        ),
    )];
    if let Some(area) = areas.ribbon {
        let desc = match areas.form {
            Form::Leaning | Form::Wings => "thin natural twine wound around the stems".to_string(),
            _ => format!("{}, tied by hand", with_article(ribbon)),
        };
        table.push(entry("ribbon_1", area, &desc));
    }

    // 자리 표의 꽃마다 작업의 꽃 줄(영어 이름·역할)을 찾아 짝짓는다
    let named: Vec<(&JobFlower, &str, Area)> = areas
        .flowers
        .iter()
        .map(|f| {
            let lines = job.input.items.iter().zip(&job.flowers);
            let (_, line) = lines
                .into_iter()
                .find(|(item, _)| item.flower == f.flower && item.color == f.color)
                .expect("자리 표의 꽃은 같은 미리보기의 입력에서 나왔다");
            (line, f.flower.as_str(), f.area)
        })
        .collect();
    let large: Vec<(&JobFlower, &str, Area)> = named
        .iter()
        .copied()
        .filter(|(line, ..)| line.role == "main")
        .collect();
    let has_mains = !large.is_empty();
    let mains = large.len();
    // 큰 꽃이 한 송이면 언제나 앞을 본다. 뒤나 옆을 보면 선물할 꽃의 얼굴이 보이지 않는다
    let first = if mains == 1 {
        0
    } else {
        (rng.next_f64() * 3.0) as usize
    };
    let mut next_bloom = blooms(&large, first).into_iter();

    // 같은 꽃·색끼리 묶어 문장에 적는다. 번호는 꽃 종류마다 이어서 센다(색이 달라도)
    let mut groups: Vec<Group> = vec![];
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for (line, slug, area) in named {
        let count = counts.entry(slug).or_default();
        *count += 1;
        let id = format!("{slug}_{count}");
        let (desc, area) = if line.role == "main" {
            next_bloom.next().expect("큰 꽃마다 하나씩 만들었다")
        } else {
            let behind = match mains {
                0 => "",
                1 => ", partly behind the large flower",
                _ => ", partly behind the larger flowers",
            };
            (sprig_or_name(slug, line).1 + behind, area)
        };
        table.push(entry(&id, area, &desc));
        match groups.iter_mut().find(|g| std::ptr::eq(g.line, line)) {
            Some(group) => group.ids.push(id),
            None => groups.push(Group {
                line,
                slug,
                ids: vec![id],
            }),
        }
    }

    let liner = has_liner(areas.form, &job.input.wrapping);
    let mut flowers = flower_text(&groups, has_mains);
    if areas.form == Form::Wings {
        flowers += stem_text(&groups);
    }
    let mut text = scene_text(
        areas.form,
        paper,
        ribbon,
        &flowers,
        mains,
        liner,
        sunlit(seed),
    );
    // 큰 꽃이 한두 송이인데 이 문장을 적으면, 비교할 꽃이 있다고 보고 꽃을 더 그리기도 한다
    if !matches!(mains, 1 | 2) {
        text += " No two blooms are quite alike: some are more open than others and some petal edges curl.";
    }
    let bare_desc = if liner {
        "only soft bare paper and tissue, no flower here".to_string()
    } else {
        format!("only the smooth bare inner side of the {paper}, no flower here")
    };
    let bare: Vec<String> = (1..=areas.bare.len())
        .map(|i| format!("bare_{i}"))
        .collect();
    for (id, area) in bare.iter().zip(&areas.bare) {
        table.push(entry(id, *area, &bare_desc));
    }
    match bare.len() {
        0 => {}
        1 => text += &format!(" The open place {} shows only bare paper.", labels(&bare)),
        _ => text += &format!(" The open places {} show only bare paper.", labels(&bare)),
    }
    format!("{text} [{}]", table.join(", "))
}

/// 같은 꽃·색 한 묶음과 그 꽃들의 이름표
struct Group<'a> {
    line: &'a JobFlower,
    slug: &'a str,
    ids: Vec<String>,
}

// 자리 표 한 줄. 시험한 글과 같게 쉼표와 쌍점 뒤를 한 칸 띄운다
fn entry(id: &str, [top, left, bottom, right]: Area, desc: &str) -> String {
    // Value를 글로 바꾸면 따옴표를 두르고 특수 문자를 이스케이프한 JSON 문자열이 된다
    let desc = Value::from(desc);
    format!(r#"{{"id": "{id}", "bbox": [{top}, {left}, {bottom}, {right}], "desc": {desc}}}"#)
}

// ["rose_1", "rose_2"] → "<rose_1> <rose_2>"
fn labels(ids: &[String]) -> String {
    let labels: Vec<String> = ids.iter().map(|id| format!("<{id}>")).collect();
    labels.join(" ")
}

// 꽃을 세어 적는 문장. 주인공 꽃이 없으면(안개꽃 다발) 줄기 수를 센다
fn flower_text(groups: &[Group], has_mains: bool) -> String {
    let (mains, others): (Vec<&Group>, Vec<&Group>) =
        groups.iter().partition(|g| g.line.role == "main");
    let mains: Vec<String> = mains
        .iter()
        .map(|g| {
            let name = if g.ids.len() == 1 {
                g.line.flower_en.clone()
            } else {
                plural(&g.line.flower_en)
            };
            let count = number(g.ids.len());
            let color = color(g.slug, g.line);
            format!("{count} {color} {name} {}", labels(&g.ids))
        })
        .collect();
    let sprigs: Vec<String> = others
        .iter()
        .map(|g| {
            let (name, _) = sprig_or_name(g.slug, g.line);
            let sprigs = if g.ids.len() == 1 { "sprig" } else { "sprigs" };
            format!(
                "{} {sprigs} of {name} {}",
                number(g.ids.len()),
                labels(&g.ids)
            )
        })
        .collect();
    let stems: usize = groups
        .iter()
        .filter(|g| !has_mains || g.line.role == "main")
        .map(|g| g.ids.len())
        .sum();
    let what = match (mains.is_empty(), sprigs.is_empty()) {
        (false, true) => join_and(&mains),
        (false, false) => format!("{}, with {}", join_and(&mains), join_and(&sprigs)),
        (true, _) => join_and(&sprigs),
    };
    match stems {
        1 => format!("Exactly {what} rises out of the paper, the only flower."),
        // 두 송이가 종이 입구를 채운다고 적으면 꽃을 더 그렸다
        2 => format!("Exactly {what} rise out of the paper, the only flowers."),
        _ => {
            format!("Exactly {what} fill the opening of the paper, and they are the only flowers.")
        }
    }
}

// 날개 모양에서는 꽃대가 다 보인다. 거베라와 카라는 꽃대에 잎이 없는데, 잎이 있다고 적으면 없는 잎을 그렸다
fn stem_text(groups: &[Group]) -> &'static str {
    if groups.iter().any(|g| matches!(g.slug, "gerbera" | "calla")) {
        " Its long smooth green stem has no leaves and runs down into the paper."
    } else {
        " Its long green stem with a few of its own leaves runs down into the paper."
    }
}

// 자리의 가로 가운데
fn middle([_, left, _, right]: Area) -> f64 {
    f64::from(left + right) / 2.0
}

// 꽃 무리에서 얼마나 옆에 있는가: 왼쪽 끝 -1, 가운데 0, 오른쪽 끝 1
fn side(x: f64, middles: &[f64]) -> f64 {
    let mean = middles.iter().sum::<f64>() / middles.len() as f64;
    let lo = middles.iter().copied().fold(f64::MAX, f64::min);
    let hi = middles.iter().copied().fold(f64::MIN, f64::max);
    (x - mean) / ((hi - lo) / 2.0).max(1.0)
}

/// 핀 모습 네 가지마다 자리의 크기에 곱할 배율. 반쯤 핀 꽃과 봉오리는 작다.
/// 키우지는 않는다. 자리는 이웃한 꽃과 합쳐 보이지 않을 만큼만 벌려 둔 것이라, 1.05배만 키워도 그 선을 넘는 짝이 크게 늘었다
const SIZES: [f64; 4] = [1.0, 0.94, 1.0, 0.80];

/// 꽃 종류마다 핀 모습 네 가지. 같은 꽃이 모두 똑같이 피면 한 송이를 복사해 붙인 그림처럼 보인다.
/// 넷째만 봉오리라서 세 송이까지는 봉오리가 나오지 않는다. 핀 채로 파는 꽃(거베라, 해바라기, 수국)은 넷째도 핀 모습이다.
/// 꽃대에 여러 송이가 달리는 꽃과 카라는 `bloom`에 글이 따로 있고, 모르는 꽃이면 None
fn looks(slug: &str) -> Option<[&'static str; 4]> {
    Some(match slug {
        // 가장자리가 말리는 것이 장미의 특징이다. 그 말 없이 "반쯤 피었고 가운데가 높다"고 적은 자리는 라넌큘러스로 그렸다
        "rose" => [
            "wide open, its loose outer petals curling back and lightly creased",
            "half open, the rims of its outer petals just curling back",
            "open, the rims of its outer petals slightly curled",
            "still a pointed rose bud with green sepals, only beginning to open",
        ],
        "ranunculus" => [
            "wide open, its many paper-thin petals loosening at the edge",
            "half open, a tight round ball of thin petals",
            "open, its thin round layers slightly uneven",
            "still a small round ranunculus bud, green at the center",
        ],
        "lisianthus" => [
            "wide open, many thin ruffled petals spreading in layers around a small yellow center",
            "half open, its thin ruffled petals still wrapped in a spiral",
            "open, its thin ruffled layers uneven at the rims",
            "still a slim twisted lisianthus bud",
        ],
        "peony" => [
            "wide open and ruffled, its large outer petals falling loosely back",
            "half open, a round cup of large petals around a ruffled center",
            "open, its large petals uneven and softly creased",
            "still a tight round peony bud",
        ],
        "carnation" => [
            "wide open, its ruffled petals with finely toothed edges spreading loosely",
            "half open, its toothed petals still bunched together",
            "open, its ruffled petals uneven",
            "still a small carnation bud, a tuft of toothed petals showing at its tip",
        ],
        "tulip" => [
            "loosely open, its petals parted",
            "closed in a smooth egg shape",
            "half open, the petals just parting at the tips",
            "still a slim closed tulip bud",
        ],
        "lily" => [
            "wide open, its long petals curling back, the stamens showing",
            "open like a trumpet, just beginning to spread",
            "fully open, its petals slightly wavy",
            "still a long closed lily bud, greenish at the tip",
        ],
        "gerbera" => [
            "open flat, a few petals slightly bent",
            "open, its petals cupped a little forward",
            "open, its petals a little uneven in length",
            "open, its petals drooping a little",
        ],
        "sunflower" => [
            "wide open, its petals curling at the tips",
            "half open, its petals still leaning over the dark center",
            "open, a few petals twisted and uneven",
            "open, its petals drooping a little",
        ],
        "hydrangea" => [
            "a full round head of many small florets",
            "a round head with small gaps between its florets",
            "a full head a little flattened on one side",
            "a round head with a few curled florets at its edge",
        ],
        _ => return None,
    })
}

/// 비슷한 겹꽃끼리 섞었을 때 그 꽃임을 알아보게 하는 특징. 적지 않으면 장미가 라넌큘러스나 리시안셔스로 바뀌어 나왔다
fn mark(slug: &str) -> &'static str {
    match slug {
        "rose" => " with a pointed spiral center and curled petal rims",
        "ranunculus" => " with many paper-thin round layers around a green center",
        "lisianthus" => " with a soft ruffled cup and a small yellow center",
        "peony" => " with a large bloom full of ruffled petals",
        "carnation" => " with finely toothed, crowded petals",
        _ => "",
    }
}

/// 글에 적을 색 이름. 스토크와 프리지아에 lavender라고 적으면 색이 아니라 라벤더꽃으로 읽어 라벤더 같은 가지를 그렸다.
/// 돌려주는 글이 `line`에서 빌린 것일 수 있어서, 같은 라이프타임 `'a`로 `line`보다 오래 쓰지 못하게 한다
fn color<'a>(slug: &str, line: &'a JobFlower) -> &'a str {
    match (slug, line.color_en.as_str()) {
        ("stock" | "freesia", "lavender") => "light purple",
        (_, color) => color,
    }
}

/// 꽃 무리의 가운데에서 이만큼까지는 가운데 꽃으로 본다(양 끝이 1)
const INNER: f64 = 0.4;

/// 큰 꽃마다의 (생김새, 자리). 받은 순서 그대로 돌려준다. 핀 모습은 같은 꽃끼리, 보는 쪽은 가운데 꽃끼리
/// 위에서부터(같은 높이면 왼쪽부터) 차례로 돌려 쓴다. 이웃한 꽃이 서로 달라진다. `first`는 가운데 꽃의 보는 쪽을 몇째부터 쓸지(0이면 앞)
fn blooms(flowers: &[(&JobFlower, &str, Area)], first: usize) -> Vec<(String, Area)> {
    let middles: Vec<f64> = flowers.iter().map(|(.., area)| middle(*area)).collect();
    let mut order: Vec<usize> = (0..flowers.len()).collect();
    order.sort_by_key(|&i| (flowers[i].2[0], flowers[i].2[1]));

    let mut blooms = vec![(String::new(), Area::default()); flowers.len()];
    let mut opened: BTreeMap<&str, usize> = BTreeMap::new();
    let mut facing = first;
    for i in order {
        let (line, slug, area) = flowers[i];
        let nth = opened.entry(slug).or_default();
        let side = side(middles[i], &middles);
        let (desc, size) = bloom(slug, line, *nth, turned(side, facing));
        *nth += 1;
        if side.abs() <= INNER {
            facing += 1;
        }
        blooms[i] = (desc, resized(area, size));
    }
    blooms
}

/// 꽃이 보는 쪽. 양옆의 꽃은 바깥을 보고, 가운데 꽃들은 `nth`에 따라 저마다 다른 쪽을 본다
fn turned(side: f64, nth: usize) -> &'static str {
    const MIDDLE: [&str; 3] = ["facing the viewer", "tilted upward", "turned slightly away"];
    match side {
        s if s < -0.7 => "seen from the side, leaning out to the left",
        s if s > 0.7 => "seen from the side, leaning out to the right",
        s if s < -INNER => "turned to the left",
        s if s > INNER => "turned to the right",
        _ => MIDDLE[nth % MIDDLE.len()],
    }
}

// 자리를 가운데는 두고 `size`배로 줄인다
fn resized([top, left, bottom, right]: Area, size: f64) -> Area {
    let scaled = |from: u16, to: u16| {
        let (from, to) = (f64::from(from), f64::from(to));
        let (middle, half) = ((from + to) / 2.0, (to - from) / 2.0 * size);
        (
            (middle - half).round() as u16,
            (middle + half).round() as u16,
        )
    };
    let ((top, bottom), (left, right)) = (scaled(top, bottom), scaled(left, right));
    [top, left, bottom, right]
}

/// 큰 꽃 한 송이의 (생김새, 자리의 크기에 곱할 배율). `nth`는 같은 꽃 가운데 몇째인지
fn bloom(slug: &str, line: &JobFlower, nth: usize, turned: &str) -> (String, f64) {
    let color = color(slug, line);
    let own_text = match slug {
        "delphinium" => format!(
            "one separate tall spike of {color} delphinium with its own thin pointed tip of small buds, many small open florets below it"
        ),
        "stock" => format!(
            "one separate upright spike of {color} stock (Matthiola) with its own pointed green tip of closed buds, double ruffled florets close together below it"
        ),
        "freesia" => format!(
            "one separate stem of {color} freesia, a row of large smooth funnel-shaped blossoms standing up along its own arching tip, plump closed buds at the very end"
        ),
        "calla" => format!(
            "one {color} calla lily, a single smooth trumpet-shaped petal around a yellow center"
        ),
        _ => {
            let (nth, any) = (nth % 4, ["open, its petals a little uneven"; 4]);
            let (look, name) = (looks(slug).unwrap_or(any)[nth], &line.flower_en);
            // 봉오리에서는 아직 그 특징이 보이지 않는다. 봉오리의 글에는 꽃 이름이 들어 있다
            let mark = if look.contains("bud") { "" } else { mark(slug) };
            return (
                format!("one real {color} {name}{mark}, {look}, {turned}"),
                SIZES[nth],
            );
        }
    };
    (own_text, 1.0)
}

/// 잔꽃과 잎: (문장에 적을 이름, 한 줄기의 생김새). 모르는 꽃이면 None
fn sprig(slug: &str, color: &str) -> Option<(String, String)> {
    let (name, look) = match slug {
        "gypsophila" => ("white baby's breath".into(), "a thin airy sprig of white baby's breath".into()),
        "matricaria" => (
            "feverfew with tiny white daisy-like flowers".into(),
            "a sprig of feverfew with tiny daisy-like flowers, white petals around a domed yellow center".into(),
        ),
        "statice" => (
            format!("{color} statice"),
            format!("a sprig of {color} statice, flat clusters of small papery {color} flowers"),
        ),
        "waxflower" => (
            format!("{color} waxflower"),
            format!("a thin woody sprig of waxflower (Chamelaucium) with a few scattered small {color} flowers, each with five round waxy petals around a darker center, and fine needle-like green leaves"),
        ),
        "eucalyptus" => ("eucalyptus".into(), "a stem of eucalyptus with round pale gray-green leaves".into()),
        "eucalyptus_parvifolia" => (
            "fine narrow-leaved eucalyptus".into(),
            "a thin branching stem of baby eucalyptus (Eucalyptus parvifolia) crowded with many tiny slim pointed leaves about two centimeters long, like small willow leaves, dusty blue-green".into(),
        ),
        "ruscus" => ("ruscus".into(), "a stem of ruscus with pointed glossy deep green leaves".into()),
        "lagurus" => ("bunny tail grass".into(), "a stem of bunny tail grass with one soft fluffy cream seed head".into()),
        "pampas" => ("pampas grass".into(), "a stem of beige pampas grass with a soft feathery plume".into()),
        "thlaspi" => ("thlaspi".into(), "a stem of light green thlaspi with many small flat round seed pods".into()),
        _ => return None,
    };
    Some((name, look))
}

// 설명을 적어 두지 않은 꽃은 색과 영어 이름으로 적는다
fn sprig_or_name(slug: &str, line: &JobFlower) -> (String, String) {
    sprig(slug, &line.color_en).unwrap_or_else(|| {
        let name = format!("{} {}", line.color_en, line.flower_en);
        let look = format!("a sprig of {name}");
        (name, look)
    })
}

/// 포장지: (종이, 어울리는 리본). 모르는 포장지면 None
fn wrap(slug: &str) -> Option<(&'static str, &'static str)> {
    Some(match slug {
        "kraft" => ("brown kraft paper", "cream satin ribbon"),
        "white" => ("soft white paper", "dusty pink satin ribbon"),
        "pink" => ("pastel pink paper", "ivory satin ribbon"),
        "lavender" => ("pale lavender paper", "white satin ribbon"),
        "sky" => ("pale sky blue paper", "white satin ribbon"),
        "mint" => ("soft mint green paper", "ivory satin ribbon"),
        "burgundy" => ("deep burgundy paper", "dusty rose satin ribbon"),
        "black" => ("matte black paper", "white satin ribbon"),
        _ => return None,
    })
}

/// 포장지 안에 흰 속지를 한 겹 더 넣을지. 넣으면 꽃집에서 받은 꽃다발에 가까워 보인다.
/// 흰 종이에서는 속지가 보이지 않는다. 고깔과 날개는 글에 이미 속지가 있고, 한 송이 소매에 넣으면 찢긴 종이처럼 나왔다
fn has_liner(form: Form, wrapping: &str) -> bool {
    wrapping != "white" && !matches!(form, Form::Cone | Form::Wings | Form::Sleeve)
}

/// 창가 햇빛으로 그릴 사진인지. 절반은 창틀 그림자가 지는 햇빛, 절반은 밝고 고른 빛이라 사진마다 분위기가 다르다
fn sunlit(seed: u32) -> bool {
    // 모양은 같은 seed의 첫 난수로 고른다. 그 난수를 또 쓰면 모양마다 빛이 정해지니 다른 데서 시작한다.
    // seed는 32비트라, 2^32를 더하면 어떤 사진의 seed와도 겹치지 않는다
    Rng::new(u64::from(seed) + (1 << 32)).next_f64() < 0.5
}

// 빛을 말하는 문장. 빛이 닿는 곳도 적는다: 누운 꽃다발은 바닥, 선 꽃다발은 벽
fn light_text(form: Form, sunlit: bool) -> String {
    let place = match form {
        Form::Cone | Form::Diagonal | Form::FromAbove | Form::Envelope | Form::Wings => "surface",
        _ => "wall",
    };
    let light = if sunlit {
        format!(
            "Bright morning sunlight comes in through a window and throws soft blurred shadows of the window frame \
             across the pale {place}, and the whole room is light"
        )
    } else {
        format!("Bright soft daylight fills the whole room and the {place} stays light and creamy")
    };
    format!("{light}, with the soft warm colors of film.")
}

// "ivory satin ribbon" → "an ivory satin ribbon"
fn with_article(noun: &str) -> String {
    let article = if noun.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    };
    format!("{article} {noun}")
}

// 첫 글자를 대문자로
fn capital(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// 1~99를 영어 낱말로. 시험한 글이 모두 숫자 대신 낱말이었다
fn number(n: usize) -> String {
    const SMALL: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 8] = [
        "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    match n {
        0..20 => SMALL[n].to_string(),
        20..100 if n.is_multiple_of(10) => TENS[n / 10 - 2].to_string(),
        20..100 => format!("{}-{}", TENS[n / 10 - 2], SMALL[n % 10]),
        _ => n.to_string(),
    }
}

/// 모양마다 다른 설명: 어디서 어떻게 찍었는지, 종이를 어떻게 감쌌는지, 꽃이 어떻게 모였는지.
/// "어떤 것은 더 작고", "줄지어 쏟아진다", "한둘은 떨어져"처럼 꽃이 더 있을 것 같은 말은 쓰지 않는다. 그 자리에 꽃을 더 그렸다
/// `flowers`는 꽃을 세어 적은 문장, `mains`는 큰 꽃이 몇 송이인지, `liner`는 흰 속지를 한 겹 더 넣을지, `sunlit`은 창가 햇빛으로 그릴지
fn scene_text(
    form: Form,
    paper: &str,
    ribbon: &str,
    flowers: &str,
    mains: usize,
    liner: bool,
    sunlit: bool,
) -> String {
    let (a_ribbon, start_paper) = (capital(&with_article(ribbon)), capital(paper));
    // 꽃이 어떻게 모였는지. 큰 꽃이 한두 송이인데 "꽃들이 서로 닿아 있다"고 적으면 꽃을 더 그렸다. 그때는 몇 송이인지 다시 말한다
    let gathered = match form {
        _ if mains == 1 => {
            "The single bloom sits in the middle with the small sprigs close around it, and bare paper shows \
             around them."
        }
        _ if mains == 2 => {
            "The two blooms sit close together in the middle with the small sprigs around them, and bare paper \
             shows around them all."
        }
        Form::Skirt => {
            "The blooms stand close together with their petals touching, the upper ones a little higher and the \
             lower ones resting on the rim of the paper, and a strip of bare paper shows behind them."
        }
        Form::Collar => {
            "The blooms are gathered in the middle of the frame and touch each other at different heights, and a \
             strip of bare paper shows between them and the rim."
        }
        Form::Standing => {
            "The blooms stand close together at slightly different heights, and bare paper shows between them and \
             the pointed corners."
        }
        Form::Cone => {
            "The blooms are stacked along the length of the bouquet: the lowest ones rest on the paper edge and \
             the highest ones reach up on longer bare stems."
        }
        Form::Funnel => {
            "The blooms peek out just above the paper, close together at slightly different heights, with a few of \
             their own long green leaves between them."
        }
        Form::Diagonal => {
            "The blooms rest close together on the folded paper at different heights, with green leaves between \
             them, and the open side of the paper stays empty."
        }
        Form::TallBack => {
            "The blooms are gathered low in the middle, touching each other at different heights, with a wide area \
             of bare paper above and beside them and a few green stems showing below."
        }
        Form::FromAbove => {
            "The blooms are gathered loosely and slightly off center, with a few of their own green leaves \
             underneath and wide bare paper all around them."
        }
        Form::Leaning => {
            "The blooms lean outward in different directions, overlapping, some seen from the side."
        }
        Form::Envelope => {
            "The blooms are gathered in the middle of the open paper at different heights, with bare paper around \
             them."
        }
        Form::Wings | Form::Sleeve => "",
    };
    let scene = match form {
        Form::Skirt => format!(
            "Indoor photograph {FILM}, a hand-tied gift bouquet standing upright on a white painted table in front of \
             a pale cream wall, soft window light from the left, camera at chest height and slightly above. Two matte \
             layers of {paper} <paper_1> wrap it: the inner sheet opens like a wide cup around the flowers, and the \
             outer sheet is gathered at the waist and flares out below like a long skirt. {flowers} {gathered} \
             {a_ribbon} <ribbon_1> is tied around the waist, one tail longer than the other."
        ),
        Form::Collar => format!(
            "Indoor photograph {FILM}, a round florist bouquet standing on a white painted table, seen from the front, \
             a warm ivory wall behind it, soft light from the upper left. Wide sheets of {paper} <paper_1> fold \
             outward all around the flowers like a loose collar with rounded, curling edges. {flowers} {gathered} \
             {a_ribbon} <ribbon_1> is tied under the collar, its tails hanging to the right."
        ),
        Form::Standing => format!(
            "Indoor photograph {FILM}, a bouquet standing on a white painted table, seen from table height, \
             window light from the right, the room behind it blurred into pale shapes. Stiff sheets of {paper} \
             <paper_1> rise around the flowers and end in several pointed corners at different heights. {flowers} \
             {gathered} {a_ribbon} <ribbon_1> is tied into a large bow at the base, its ends lying on the table."
        ),
        Form::Cone => format!(
            "Indoor photograph {FILM}, taken straight from above, a long slim bouquet lying flat on a white \
             surface, bright warm daylight, a soft shadow along its right side. One sheet of {paper} <paper_1> is \
             rolled into a narrow cone with a smooth folded front, and a crumpled edge of white tissue shows at its \
             opening. {flowers} {gathered} A narrow {ribbon} <ribbon_1> is tied around the waist, and the paper \
             below it is twisted and creased."
        ),
        Form::Funnel => format!(
            "Indoor photograph {FILM}, a slim tall bouquet standing upright on a white painted shelf in front of a \
             pale gray wall, soft morning light. Crisp, slightly translucent {paper} <paper_1> forms a narrow funnel \
             with straight folded edges, and the green stems show faintly through it. {flowers} {gathered} {a_ribbon} \
             <ribbon_1> is tied into a loose bow, its long tails falling down the front."
        ),
        Form::Diagonal => format!(
            "Indoor photograph {FILM}, taken from above, a bouquet lying diagonally on a warm beige surface, the \
             flowers at the upper right and the stems at the lower left, bright daylight from the window. A sheet of \
             {paper} <paper_1> is folded across it in flat overlapping folds that leave the right side open. \
             {flowers} {gathered} {a_ribbon} <ribbon_1> is wound around the stems, and the cut stem ends stick out \
             below it."
        ),
        Form::TallBack => format!(
            "Indoor photograph {FILM}, a hand-tied bouquet standing on a table with a pale linen cloth in front of a \
             plain off-white wall, soft daylight from the left. One large sheet of {paper} <paper_1> rises behind the \
             flowers to a tall point, and its two sides fold loosely across the front and narrow down to the waist, \
             with natural creases. {flowers} {gathered} {a_ribbon} <ribbon_1> is tied around the waist, its tails \
             uneven."
        ),
        Form::FromAbove => format!(
            "Photograph {FILM}, taken from above, looking down into a loose bouquet on a pale stone floor in open \
             shade. Wide, softly crumpled sheets of {paper} <paper_1> fill most of the frame. {flowers} {gathered}"
        ),
        Form::Leaning => format!(
            "Indoor photograph {FILM}, a rustic bouquet propped up against a pale cream wall on a white wooden bench, \
             leaning to one side, bright soft light from the left. {start_paper} <paper_1> is wrapped loosely around \
             it: one corner stands up high behind the flowers, and the front is crumpled and folded down. {flowers} \
             {gathered} Thin natural twine <ribbon_1> is wound several times around the stems."
        ),
        Form::Envelope => format!(
            "Indoor photograph {FILM}, taken from above, a bouquet lying on a wrinkled pale linen cloth in bright \
             daylight. Several sheets of {paper} <paper_1> open wide around the flowers like an open envelope, one \
             long fold along each side and a little white tissue inside. {flowers} {gathered} {a_ribbon} <ribbon_1> is \
             tied in a soft bow where the paper narrows."
        ),
        Form::Wings => format!(
            "Indoor photograph {FILM}, taken from above, a single-stem flower gift lying on a light gray table, \
             soft daylight. White tissue opens like two wings around the stem inside a small cone of {paper} \
             <paper_1>. {flowers} Thin natural twine <ribbon_1> is wound around the narrow end, and a loose piece of \
             twine lies beside it."
        ),
        Form::Sleeve => format!(
            "Indoor photograph {FILM}, a single-stem flower gift propped up against a plain pale wall on a white \
             wooden shelf, soft window light. A slim sleeve of {paper} <paper_1> wraps the long stem and opens just \
             below the bloom. {flowers} A narrow {ribbon} <ribbon_1> is tied around the middle of the sleeve with two \
             long tails."
        ),
    };
    let liner = if liner {
        format!(
            " Inside the {paper} a second layer of thin white tissue paper peeks out around the flowers with a soft \
             ruffled edge."
        )
    } else {
        String::new()
    };
    let light = light_text(form, sunlit);
    format!(
        "{scene}{liner} {light} The paper and the ribbon are plain and unprinted, and the bouquet is alone in the \
         frame."
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use bouquet_core::areas::{Area, FlowerArea};
    use bouquet_core::form::{forms_of, seed_for};
    use bouquet_core::input::{BouquetInput, ItemInput, Shape, Size};
    use std::collections::BTreeSet;

    use crate::job::{JobFlower, View};

    // (slug, 영어 이름, 색 slug, 영어 색, 역할, 송이 수)
    type Line = (
        &'static str,
        &'static str,
        &'static str,
        &'static str,
        &'static str,
        u16,
    );

    fn job(form: Form, wrapping: (&str, &str), lines: &[Line]) -> Job {
        Job {
            preview_id: "Ab3dE6gH9k".into(),
            input: BouquetInput {
                shape: form.shape(),
                size: (form.shape() != Shape::Single).then_some(Size::M),
                wrapping: wrapping.0.into(),
                items: lines
                    .iter()
                    .map(|l| ItemInput {
                        flower: l.0.into(),
                        color: l.2.into(),
                        stems: l.5,
                    })
                    .collect(),
            },
            seed: 7,
            attempt: 1,
            flowers: lines
                .iter()
                .map(|l| JobFlower {
                    flower_en: l.1.into(),
                    color_en: l.3.into(),
                    role: l.4.into(),
                    stems: l.5,
                })
                .collect(),
            wrapping_en: wrapping.1.into(),
            view: View::Front,
            areas: None,
        }
    }

    // 꽃을 왼쪽에서 오른쪽으로 한 줄로 늘어놓은 자리 표
    fn row(form: Form, lines: &[Line], bare: usize) -> Areas {
        let stems = lines.iter().flat_map(|l| (0..l.5).map(move |_| l));
        let spot = |i: usize| -> Area {
            let left = 100 + 15 * i as u16;
            [300, left, 400, left + 80]
        };
        Areas {
            form,
            paper: [50, 100, 950, 900],
            ribbon: (form != Form::FromAbove).then_some([600, 400, 760, 600]),
            flowers: stems
                .enumerate()
                .map(|(i, l)| FlowerArea {
                    flower: l.0.into(),
                    color: l.2.into(),
                    area: spot(i),
                })
                .collect(),
            bare: (0..bare)
                .map(|i| [100, 200 + 120 * i as u16, 200, 300 + 120 * i as u16])
                .collect(),
        }
    }

    const KRAFT: (&str, &str) = ("kraft", "brown kraft paper");
    const ROSES: Line = ("rose", "rose", "red", "red", "main", 3);
    const STOCKS: Line = ("stock", "stock flower", "lavender", "lavender", "main", 2);
    const BREATH: Line = ("gypsophila", "baby's breath", "white", "white", "filler", 2);

    fn all_forms() -> impl Iterator<Item = Form> {
        let shapes = [Shape::Round, Shape::OneSide, Shape::Natural, Shape::Single];
        shapes.into_iter().flat_map(|s| forms_of(s).iter().copied())
    }

    // 문장과 자리 표로 나눈다
    fn split(prompt: &str) -> (&str, Vec<serde_json::Value>) {
        let at = prompt.find(" [{").expect("자리 표가 있다");
        (
            &prompt[..at],
            serde_json::from_str(&prompt[at + 1..]).unwrap(),
        )
    }

    fn labels(text: &str) -> Vec<&str> {
        text.split('<')
            .skip(1)
            .map(|t| t.split('>').next().unwrap())
            .collect()
    }

    #[test]
    fn a_whole_prompt_reads_like_this() {
        let lines = [ROSES, BREATH];
        let mut areas = row(Form::TallBack, &lines, 1);
        // 한가운데 꽃은 방향을 seed로 고르므로, 첫째와 셋째를 양옆으로 벌려 문장이 정해지게 한다
        areas.flowers[1].area = [310, 400, 410, 480];
        areas.flowers[2].area = [310, 700, 410, 780];
        // 2는 밝고 고른 빛이 나오는 seed다
        let prompt = front_prompt(&job(Form::TallBack, KRAFT, &lines), &areas, 2);
        let (text, table) = split(&prompt);
        assert_eq!(
            text,
            "Indoor photograph shot in bright daylight on Kodak Portra 400 film with natural grain and warm organic \
             colors, a hand-tied bouquet standing on a table with a pale linen cloth in front of a plain off-white \
             wall, soft daylight from the left. One large sheet of brown kraft paper <paper_1> rises behind the \
             flowers to a tall point, and its two sides fold loosely across the front and narrow down to the waist, \
             with natural creases. Exactly three red roses <rose_1> <rose_2> <rose_3>, with two sprigs of white baby's \
             breath <gypsophila_1> <gypsophila_2> fill the opening of the paper, and they are the only flowers. The \
             blooms are gathered low in the middle, touching each other at different heights, with a wide area of bare \
             paper above and beside them and a few green stems showing below. A cream satin ribbon <ribbon_1> is tied \
             around the waist, its tails uneven. Inside the brown kraft paper a second layer of thin white tissue \
             paper peeks out around the flowers with a soft ruffled edge. Bright soft daylight fills the whole room \
             and the wall stays light and creamy, with the soft warm colors of film. The paper and the ribbon are \
             plain and unprinted, and the bouquet is alone in the frame. No two blooms are quite alike: some are more \
             open than others and some petal edges curl. The open place <bare_1> shows only bare paper."
        );
        assert_eq!(table[0]["id"], "paper_1");
        assert_eq!(table[0]["bbox"], serde_json::json!([50, 100, 950, 900]));
        assert_eq!(table[1]["desc"], "a cream satin ribbon, tied by hand");
        assert_eq!(
            table[2]["desc"],
            "one real red rose with a pointed spiral center and curled petal rims, wide open, its loose outer petals \
             curling back and lightly creased, seen from the side, leaning out to the left"
        );
        assert_eq!(
            table[4]["desc"],
            "one real red rose with a pointed spiral center and curled petal rims, open, the rims of its outer petals \
             slightly curled, seen from the side, leaning out to the right"
        );
        assert_eq!(
            table[5]["desc"],
            "a thin airy sprig of white baby's breath, partly behind the larger flowers"
        );
        assert_eq!(
            table[7]["desc"],
            "only soft bare paper and tissue, no flower here"
        );
    }

    #[test]
    fn every_photo_is_shot_on_film() {
        // 필름 사진이라고 적자 그림자와 종이 주름이 살아났다. "밝고 화사하게", "맑고 또렷한 색"은 빛을 고르게 만들어 그림처럼 보였다
        for form in all_forms() {
            let start = match form {
                Form::FromAbove => "Photograph",
                _ => "Indoor photograph",
            };
            let film = "shot in bright daylight on Kodak Portra 400 film with natural grain and warm organic colors";
            for sunlit in [true, false] {
                let text = scene(form, sunlit);
                assert!(
                    text.starts_with(&format!("{start} {film}, ")),
                    "{form:?} {text}"
                );
                for word in ["Full-color", "fresh clear", "airy", "glow"] {
                    assert!(!text.contains(word), "{form:?}: {word}");
                }
            }
        }
    }

    #[test]
    fn a_standing_bouquet_stands_on_something() {
        // "벽 앞에 서 있다"고만 적으면 바닥이 보이지 않아 벽에 떠 있는 꽃다발이 나왔다
        for (form, on) in [
            (Form::Skirt, "on a white painted table"),
            (Form::Collar, "on a white painted table"),
            (Form::Funnel, "on a white painted shelf"),
            (Form::TallBack, "on a table with a pale linen cloth"),
            (Form::Leaning, "on a white wooden bench"),
            (Form::Sleeve, "on a white wooden shelf"),
        ] {
            let text = scene(form, true);
            assert!(text.contains(on), "{form:?} {text}");
        }
    }

    #[test]
    fn the_paper_is_thin_and_crumpled_by_hand() {
        // "부드러운 주름"이라고만 적으면 플라스틱처럼 매끈한 종이가 나왔다
        let prompt = front_prompt(
            &job(Form::Skirt, KRAFT, &[ROSES]),
            &row(Form::Skirt, &[ROSES], 1),
            1,
        );
        let (_, table) = split(&prompt);
        assert_eq!(
            table[0]["desc"],
            "thin brown kraft paper, crumpled by hand, with many small wrinkles, finger dents and sharp fold lines, \
             daylight shining through it in places, edges cut unevenly"
        );
    }

    // 큰 꽃 `n`송이를 왼쪽에서 오른쪽으로 놓은 꽃다발에서 꽃마다의 (생김새, 자리)
    fn blooms_of(slug: &'static str, n: u16) -> Vec<(String, Vec<u64>)> {
        let lines = [(slug, slug, "white", "white", "main", n)];
        let areas = row(Form::Skirt, &lines, 0);
        let prompt = front_prompt(&job(Form::Skirt, KRAFT, &lines), &areas, 1);
        let (_, table) = split(&prompt);
        let flowers = table
            .iter()
            .filter(|r| r["id"].as_str().unwrap().starts_with(slug));
        flowers
            .map(|r| {
                let area = r["bbox"].as_array().unwrap().iter();
                (
                    r["desc"].as_str().unwrap().to_string(),
                    area.map(|v| v.as_u64().unwrap()).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn flowers_of_one_kind_open_in_four_different_ways() {
        // 여덟 송이가 모두 똑같이 피면 한 송이를 복사해 붙인 그림처럼 보였다
        let blooms = blooms_of("rose", 8);
        for (look, times) in [
            ("wide open, its loose outer petals curling back", 2),
            (
                "half open, the rims of its outer petals just curling back",
                2,
            ),
            ("open, the rims of its outer petals slightly curled", 2),
            ("still a pointed rose bud with green sepals", 2),
        ] {
            let found = blooms
                .iter()
                .filter(|(desc, _)| desc.contains(&format!(", {look}")));
            assert_eq!(found.count(), times, "{look}: {blooms:?}");
        }
    }

    #[test]
    fn similar_flowers_are_told_apart_by_their_own_marks() {
        // 장미, 라넌큘러스, 리시안셔스를 섞으면 서로 바뀌어 나왔다. 흰 꽃 일곱 송이가 모두 라넌큘러스가 되기도 했다
        for (slug, mark) in [
            ("rose", "a pointed spiral center and curled petal rims"),
            (
                "ranunculus",
                "many paper-thin round layers around a green center",
            ),
            ("lisianthus", "a soft ruffled cup and a small yellow center"),
            ("peony", "a large bloom full of ruffled petals"),
            ("carnation", "finely toothed, crowded petals"),
        ] {
            let blooms = blooms_of(slug, 4);
            let start = format!("one real white {slug} with {mark}, ");
            for (desc, _) in &blooms[..3] {
                assert!(desc.starts_with(&start), "{desc}");
            }
            // 봉오리에서는 아직 보이지 않는 특징이라, 대신 무슨 꽃의 봉오리인지 적는다
            assert!(!blooms[3].0.contains(mark), "{}", blooms[3].0);
            let bud = format!("{slug} bud");
            assert!(blooms[3].0.contains(&bud), "{}", blooms[3].0);
        }
        // 모양이 뚜렷한 꽃은 이름이면 된다
        assert!(
            blooms_of("tulip", 1)[0]
                .0
                .starts_with("one real white tulip, ")
        );
    }

    #[test]
    fn up_to_three_flowers_of_a_kind_have_no_bud() {
        // 장미 세 송이를 골랐는데 하나가 봉오리면 덜 받은 것 같다
        for slug in ["rose", "ranunculus", "tulip", "lily"] {
            for n in 1..=4 {
                let buds = blooms_of(slug, n)
                    .iter()
                    .filter(|(desc, _)| desc.contains("bud"))
                    .count();
                assert_eq!(buds, usize::from(n == 4), "{slug} {n}");
            }
        }
    }

    #[test]
    fn flowers_without_buds_in_a_shop_get_none() {
        // 거베라, 해바라기, 수국은 핀 채로 파는 꽃이다
        for slug in ["hydrangea", "gerbera", "sunflower"] {
            for (desc, _) in blooms_of(slug, 8) {
                assert!(!desc.contains("bud"), "{desc}");
            }
        }
    }

    #[test]
    fn a_bud_gets_a_smaller_place_and_no_flower_a_larger_one() {
        // row()의 자리는 폭 80, 높이 100이다
        let size = |(_, area): &(String, Vec<u64>)| (area[3] - area[1], area[2] - area[0]);
        let blooms = blooms_of("rose", 4);
        assert_eq!(size(&blooms[0]), (80, 100));
        assert_eq!(size(&blooms[3]), (64, 80));
        // 봉오리의 가운데는 그대로다. 넷째의 자리는 가로 145~225, 세로 300~400이었다
        assert_eq!(blooms[3].1, [310, 153, 390, 217]);
        // 꽃끼리 합쳐 보이지 않을 만큼만 벌려 둔 자리라서 활짝 핀 꽃도 키우지 않는다
        for bloom in blooms_of("tulip", 8) {
            let (width, height) = size(&bloom);
            assert!(width <= 80 && height <= 100, "{bloom:?}");
        }
    }

    #[test]
    fn outer_flowers_look_outward() {
        let sides = [-1.0, -0.5, 0.5, 1.0].map(|side| turned(side, 0));
        assert_eq!(
            sides,
            [
                "seen from the side, leaning out to the left",
                "turned to the left",
                "turned to the right",
                "seen from the side, leaning out to the right"
            ]
        );
        // 가운데 꽃들은 차례로 다른 쪽을 본다
        let middle: BTreeSet<&str> = (0..3).map(|nth| turned(0.0, nth)).collect();
        assert_eq!(middle.len(), 3);
        assert_eq!(turned(0.0, 0), turned(0.0, 3));
    }

    #[test]
    fn a_flower_alone_faces_the_viewer() {
        // 보는 쪽을 돌려 쓰자 거베라 한 송이가 뒷모습으로 나왔다
        for slug in ["gerbera", "rose", "sunflower"] {
            let lines = [(slug, slug, "white", "white", "main", 1)];
            let areas = row(Form::Wings, &lines, 0);
            for seed in 0..10 {
                let prompt = front_prompt(&job(Form::Wings, KRAFT, &lines), &areas, seed);
                assert!(prompt.contains(", facing the viewer\""), "{seed} {prompt}");
            }
        }
    }

    // 이 모양과 포장지로 만든 글에 우리가 넣는 속지 문장이 몇 번 나오는지
    fn liners(form: Form, wrapping: &str) -> usize {
        let prompt = front_prompt(
            &job(form, (wrapping, "plain paper"), &[ROSES]),
            &row(form, &[ROSES], 1),
            1,
        );
        prompt
            .matches("a second layer of thin white tissue paper")
            .count()
    }

    #[test]
    fn colored_paper_gets_a_white_tissue_liner() {
        for form in [
            Form::Skirt,
            Form::Collar,
            Form::Standing,
            Form::Funnel,
            Form::Diagonal,
            Form::TallBack,
            Form::FromAbove,
            Form::Leaning,
            Form::Envelope,
        ] {
            for wrapping in [
                "kraft", "pink", "lavender", "sky", "mint", "burgundy", "black",
            ] {
                assert_eq!(liners(form, wrapping), 1, "{form:?} {wrapping}");
            }
        }
    }

    #[test]
    fn no_liner_where_it_would_not_show_or_is_already_there() {
        // 흰 종이에서는 속지가 보이지 않았다
        for form in all_forms() {
            assert_eq!(liners(form, "white"), 0, "{form:?}");
        }
        // 고깔과 날개는 글에 이미 속지가 있고, 한 송이 소매에 넣으면 찢긴 종이처럼 나왔다
        for form in [Form::Cone, Form::Wings, Form::Sleeve] {
            assert_eq!(liners(form, "black"), 0, "{form:?}");
        }
    }

    // 이 모양의 장면 문장. 꽃은 빛과 상관없으니 짧게 적는다
    fn scene(form: Form, sunlit: bool) -> String {
        let (paper, ribbon) = ("brown kraft paper", "cream satin ribbon");
        scene_text(
            form,
            paper,
            ribbon,
            "Exactly three red roses.",
            3,
            false,
            sunlit,
        )
    }

    #[test]
    fn half_of_the_photos_of_every_shape_get_window_sunlight() {
        // 모양은 같은 seed의 첫 난수로 고른다. 빛까지 그 난수로 고르면 어떤 모양은 늘 햇빛이 된다
        for form in all_forms() {
            let sunny = (0..200)
                .filter(|i| sunlit(seed_for(form, i * 1000)))
                .count();
            assert!((70..=130).contains(&sunny), "{form:?} {sunny}/200");
        }
    }

    #[test]
    fn the_seed_decides_the_light() {
        let (job, areas) = (
            job(Form::Skirt, KRAFT, &[ROSES]),
            row(Form::Skirt, &[ROSES], 1),
        );
        for seed in 0..50 {
            let prompt = front_prompt(&job, &areas, seed);
            assert_eq!(
                prompt.contains("shadows of the window frame"),
                sunlit(seed),
                "{seed}"
            );
        }
    }

    // 빛이 닿는 곳: 선 꽃다발은 벽, 누운 꽃다발은 바닥
    fn place(form: Form) -> &'static str {
        match form {
            Form::Cone | Form::Diagonal | Form::FromAbove | Form::Envelope | Form::Wings => {
                "surface"
            }
            _ => "wall",
        }
    }

    #[test]
    fn sunlight_falls_on_the_wall_or_on_the_surface_the_bouquet_lies_on() {
        for form in all_forms() {
            let place = place(form);
            let light = format!(
                " Bright morning sunlight comes in through a window and throws soft blurred shadows of the window \
                 frame across the pale {place}, and the whole room is light, with the soft warm colors of film. The \
                 paper and the ribbon are plain"
            );
            let text = scene(form, true);
            assert!(text.contains(&light), "{form:?} {text}");
            // 고른 빛과 햇빛을 함께 말하면 어느 쪽도 아니게 된다
            assert!(!text.contains("Bright soft daylight"), "{form:?}");
        }
    }

    #[test]
    fn the_other_photos_keep_the_bright_even_light() {
        // 필름이라고만 적으면 방이 어두워졌다. 벽이나 바닥이 환하다고 함께 적는다
        for form in all_forms() {
            let text = scene(form, false);
            let light = format!(
                " Bright soft daylight fills the whole room and the {} stays light and creamy, with the soft warm \
                 colors of film. The paper",
                place(form)
            );
            assert!(text.contains(&light), "{form:?} {text}");
            assert!(!text.contains("window frame"), "{form:?}");
        }
    }

    #[test]
    fn the_empty_places_mention_the_tissue_only_when_there_is_a_liner() {
        let bare = |wrapping| {
            let prompt = front_prompt(
                &job(Form::Skirt, (wrapping, "plain paper"), &[ROSES]),
                &row(Form::Skirt, &[ROSES], 2),
                1,
            );
            let (_, table) = split(&prompt);
            let places = table
                .iter()
                .filter(|r| r["id"].as_str().unwrap().starts_with("bare_"));
            places
                .map(|r| r["desc"].as_str().unwrap().to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            bare("mint"),
            ["only soft bare paper and tissue, no flower here"; 2]
        );
        assert_eq!(
            bare("white"),
            ["only the smooth bare inner side of the soft white paper, no flower here"; 2]
        );
    }

    #[test]
    fn every_label_has_one_area_and_every_area_one_label() {
        // 이름표가 하나라도 빠지면 그 꽃은 아무 데나 그려지거나 빠진다
        for form in all_forms() {
            for lines in [&[ROSES, STOCKS, BREATH][..], &[ROSES], &[BREATH]] {
                for bare in 0..=4 {
                    let prompt = front_prompt(&job(form, KRAFT, lines), &row(form, lines, bare), 3);
                    let (text, table) = split(&prompt);
                    let ids: Vec<&str> = table.iter().map(|r| r["id"].as_str().unwrap()).collect();
                    let unique: BTreeSet<&str> = ids.iter().copied().collect();
                    assert_eq!(unique.len(), ids.len(), "{form:?}: {ids:?}");
                    let mut cited = labels(text);
                    cited.sort_unstable();
                    assert_eq!(
                        cited,
                        unique.into_iter().collect::<Vec<_>>(),
                        "{form:?} {bare}"
                    );
                    let stems: u16 = lines.iter().map(|l| l.5).sum();
                    let ribbon = usize::from(form != Form::FromAbove);
                    assert_eq!(
                        ids.len(),
                        usize::from(stems) + 1 + ribbon + bare,
                        "{form:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn colors_of_one_flower_share_the_numbering_but_are_listed_apart() {
        let cream = ("rose", "rose", "cream", "cream", "main", 2);
        let prompt = front_prompt(
            &job(Form::Collar, KRAFT, &[ROSES, cream]),
            &row(Form::Collar, &[ROSES, cream], 0),
            1,
        );
        assert!(
            prompt.contains("Exactly three red roses <rose_1> <rose_2> <rose_3> and two cream roses <rose_4> <rose_5> fill"),
            "{prompt}"
        );
    }

    #[test]
    fn a_single_flower_is_called_the_only_one() {
        let one = ("sunflower", "sunflower", "yellow", "yellow", "main", 1);
        for form in [Form::Wings, Form::Sleeve] {
            let prompt = front_prompt(&job(form, KRAFT, &[one]), &row(form, &[one], 0), 1);
            assert!(
                prompt.contains("Exactly one yellow sunflower <sunflower_1> rises out of the paper, the only flower."),
                "{prompt}"
            );
        }
    }

    #[test]
    fn one_or_two_blooms_are_not_compared_with_others() {
        // "두 송이도 서로 똑같지 않고 어떤 것은 더 피었다"고 적으면 한두 송이 주문에 꽃을 더 그리기도 했다
        let compared = |form, lines: &[Line]| {
            front_prompt(&job(form, KRAFT, lines), &row(form, lines, 0), 1)
                .contains("No two blooms are quite alike")
        };
        let one = ("lisianthus", "lisianthus", "white", "white", "main", 1);
        for form in [Form::Wings, Form::Sleeve] {
            assert!(!compared(form, &[one]), "{form:?}");
        }
        // 안개꽃을 곁들여도 큰 꽃만 센다. 한 송이씩 두 가지도 두 송이다
        let tulip = ("tulip", "tulip", "pink", "pink", "main", 1);
        assert!(!compared(Form::Skirt, &[one, BREATH]));
        assert!(!compared(Form::Skirt, &[one, tulip, BREATH]));
        assert!(compared(Form::Skirt, &[ROSES]));
        // 큰 꽃이 없는 안개꽃 다발은 그대로다
        assert!(compared(Form::Skirt, &[BREATH]));
    }

    #[test]
    fn one_or_two_blooms_among_sprigs_are_counted_again() {
        // "꽃들이 서로 닿아 있다", "입구를 채운다"고 적으면 장미 한두 송이에 안개꽃을 곁들인 주문에 장미를 더 그렸다
        for form in all_forms().filter(|f| f.shape() != Shape::Single) {
            let text = |n| {
                let lines = [("rose", "rose", "red", "red", "main", n), BREATH];
                front_prompt(&job(form, KRAFT, &lines), &row(form, &lines, 2), 1)
            };
            let (one, two, three) = (text(1), text(2), text(3));
            for (few, sentence) in [
                (
                    &one,
                    " The single bloom sits in the middle with the small sprigs close around it",
                ),
                (
                    &two,
                    " The two blooms sit close together in the middle with the small sprigs around them",
                ),
            ] {
                assert!(few.contains(sentence), "{form:?}: {few}");
                for more in ["The blooms", "fill the opening", "No two blooms"] {
                    assert!(!few.contains(more), "{form:?}: {few}");
                }
            }
            assert!(!one.contains("larger flowers"), "{form:?}: {one}");
            // 세 송이부터는 모양마다 다른 문장을 그대로 쓴다
            assert!(three.contains(" The blooms "), "{form:?}: {three}");
            assert!(three.contains("larger flowers"), "{form:?}: {three}");
        }
    }

    #[test]
    fn a_flower_without_stem_leaves_is_not_given_any() {
        // 거베라와 카라는 꽃대에 잎이 없는데, 잎이 있다고 적어서 없는 잎을 그렸다
        let stem = |slug: &'static str| {
            let one = [(slug, slug, "white", "white", "main", 1)];
            front_prompt(
                &job(Form::Wings, KRAFT, &one),
                &row(Form::Wings, &one, 0),
                1,
            )
        };
        for slug in ["gerbera", "calla"] {
            let text = stem(slug);
            assert!(
                text.contains(
                    " Its long smooth green stem has no leaves and runs down into the paper."
                ),
                "{text}"
            );
            assert!(!text.contains("its own leaves"), "{text}");
        }
        assert!(stem("rose").contains(
            " Its long green stem with a few of its own leaves runs down into the paper."
        ));
    }

    #[test]
    fn a_bouquet_of_only_sprigs_counts_the_sprigs() {
        let nine = ("gypsophila", "baby's breath", "white", "white", "filler", 9);
        let prompt = front_prompt(
            &job(Form::Skirt, KRAFT, &[nine]),
            &row(Form::Skirt, &[nine], 0),
            1,
        );
        assert!(
            prompt.contains("Exactly nine sprigs of white baby's breath <gypsophila_1>"),
            "{prompt}"
        );
        // 앞을 가리는 큰 꽃이 없다
        assert!(
            !prompt.contains("partly behind the larger flowers"),
            "{prompt}"
        );
    }

    #[test]
    fn no_wording_that_made_the_ai_add_flowers_or_darken_the_room() {
        // 풍성하다는 말은 송이를 늘렸고(10 → 12), "꽃잎 하나는 옅게"는 해바라기에 흰 꽃잎을 만들었다.
        // "어떤 것은 더 작고", "줄지어 쏟아진다", "한둘은 떨어져"는 바로 그런 꽃을 하나둘 더 그렸다
        for form in all_forms() {
            for wrapping in ["kraft", "black"] {
                let prompt = front_prompt(
                    &job(form, (wrapping, "paper"), &[ROSES]),
                    &row(form, &[ROSES], 2),
                    1,
                );
                let text = prompt.to_lowercase();
                for word in [
                    "generous",
                    "dome",
                    "lush",
                    "abundan",
                    "paler",
                    "dark",
                    "charcoal",
                    "matte matte",
                    " a ivory",
                    "narrow wide",
                    "some smaller",
                    "loose row",
                    "standing apart",
                ] {
                    assert!(!text.contains(word), "{form:?}: {word}");
                }
            }
        }
    }

    #[test]
    fn a_vowel_gets_the_right_article() {
        let prompt = front_prompt(
            &job(Form::Collar, ("pink", "pastel pink paper"), &[ROSES]),
            &row(Form::Collar, &[ROSES], 0),
            1,
        );
        assert!(
            prompt.contains("An ivory satin ribbon <ribbon_1> is tied"),
            "{prompt}"
        );
        assert!(
            prompt.contains(r#""desc": "an ivory satin ribbon, tied by hand""#),
            "{prompt}"
        );
    }

    #[test]
    fn long_flowers_each_get_a_tip_of_their_own() {
        // 꽃대마다 끝이 따로 보인다고 적자, 뭉쳐 보이던 델피니움 6대가 6대로 나왔다
        let prompt = front_prompt(
            &job(Form::Skirt, KRAFT, &[STOCKS]),
            &row(Form::Skirt, &[STOCKS], 0),
            1,
        );
        let (_, table) = split(&prompt);
        assert_eq!(
            table[2]["desc"],
            "one separate upright spike of light purple stock (Matthiola) with its own pointed green tip of closed \
             buds, double ruffled florets close together below it"
        );
    }

    #[test]
    fn a_freesia_has_large_smooth_blossoms() {
        // "깔때기 모양 꽃이 줄지어 달렸다"고만 적으면 꽃이 잘고 가장자리가 너덜너덜해 스타티스처럼 보였다
        let freesias = ("freesia", "freesia", "white", "white", "main", 2);
        let (job, areas) = (
            job(Form::Skirt, KRAFT, &[freesias]),
            row(Form::Skirt, &[freesias], 0),
        );
        let (_, table) = split(&front_prompt(&job, &areas, 1));
        assert_eq!(
            table[2]["desc"],
            "one separate stem of white freesia, a row of large smooth funnel-shaped blossoms standing up along its \
             own arching tip, plump closed buds at the very end"
        );
    }

    #[test]
    fn lavender_stocks_and_freesias_are_called_light_purple() {
        // lavender stock이라고 적으면 색이 아니라 라벤더꽃으로 읽었다. 스토크 10대가 라벤더 12대로 나왔다.
        // 프리지아는 라벤더나 스타티스의 가지 같았다
        let text = |line: Line| {
            let (job, areas) = (
                job(Form::Skirt, KRAFT, &[line]),
                row(Form::Skirt, &[line], 0),
            );
            front_prompt(&job, &areas, 1)
        };
        let stocks = text(STOCKS);
        assert!(
            stocks.contains("Exactly two light purple stock flowers"),
            "{stocks}"
        );
        assert!(!stocks.contains("lavender"), "{stocks}");
        let freesias = text(("freesia", "freesia", "lavender", "lavender", "main", 2));
        assert!(freesias.contains("two light purple freesias"), "{freesias}");
        assert!(!freesias.contains("lavender"), "{freesias}");
        // 스토크의 다른 색과, 꽃송이가 둥근 꽃의 lavender는 그대로 적는다. 그 말로도 제 꽃이 나왔다
        let white = text(("stock", "stock flower", "white", "white", "main", 2));
        assert!(white.contains("two white stock flowers"), "{white}");
        let round = ("hydrangea", "hydrangea", "lavender", "lavender", "main", 2);
        let round = text(round);
        assert!(round.contains("two lavender hydrangeas"), "{round}");
    }

    #[test]
    fn the_same_seed_gives_the_same_text_and_another_seed_varies_the_blooms() {
        let (job, areas) = (
            job(Form::Skirt, KRAFT, &[ROSES]),
            row(Form::Skirt, &[ROSES], 0),
        );
        assert_eq!(front_prompt(&job, &areas, 5), front_prompt(&job, &areas, 5));
        let texts: BTreeSet<String> = (0..10)
            .map(|seed| front_prompt(&job, &areas, seed))
            .collect();
        assert!(texts.len() > 3, "{}", texts.len());
    }

    #[test]
    fn counts_are_written_as_words() {
        for (n, word) in [
            (1, "one"),
            (12, "twelve"),
            (20, "twenty"),
            (21, "twenty-one"),
            (50, "fifty"),
            (99, "ninety-nine"),
        ] {
            assert_eq!(number(n), word);
        }
    }

    // 시드 CSV의 한 열을 뽑는다
    fn seed_rows(file: &str) -> Vec<Vec<String>> {
        let path = format!("{}/../db/seed/{file}", env!("CARGO_MANIFEST_DIR"));
        let csv = std::fs::read_to_string(path).unwrap();
        csv.lines()
            .skip(1)
            .map(|l| l.split(',').map(str::to_string).collect())
            .collect()
    }

    #[test]
    fn every_sprig_and_wrapping_in_the_seed_has_its_own_words() {
        // 이름만 적으면 AI가 마트리카리아나 스토크를 다른 꽃으로 그렸다. 새 꽃이나 포장지를 넣으면 여기도 채운다
        for flower in seed_rows("flowers.csv")
            .iter()
            .filter(|r| r[3] != "main" && r.last().unwrap() != "true")
        {
            assert!(sprig(&flower[0], "white").is_some(), "{}", flower[0]);
        }
        for wrapping in seed_rows("wrappings.csv") {
            assert!(wrap(&wrapping[0]).is_some(), "{}", wrapping[0]);
        }
    }

    #[test]
    fn every_large_flower_in_the_seed_has_its_own_looks() {
        // 새 꽃을 넣으면 핀 모습도 적는다. 장미의 글을 수국에 쓰자 작약과 섞인 듯한 꽃이 나왔다
        for flower in seed_rows("flowers.csv").iter().filter(|r| r[3] == "main") {
            let slug = flower[0].as_str();
            let own_text = matches!(slug, "delphinium" | "stock" | "freesia" | "calla");
            assert_eq!(looks(slug).is_some(), !own_text, "{slug}");
        }
    }

    #[test]
    fn an_unknown_sprig_or_wrapping_falls_back_to_its_english_name() {
        // 워커보다 카탈로그가 먼저 바뀌면(새 꽃) 멈추지 않고 이름으로 그린다
        let fern = ("fern", "fern", "green", "green", "greenery", 2);
        let prompt = front_prompt(
            &job(Form::Skirt, ("jute", "rough jute cloth"), &[ROSES, fern]),
            &row(Form::Skirt, &[ROSES, fern], 0),
            1,
        );
        assert!(
            prompt.contains("two sprigs of green fern <fern_1>"),
            "{prompt}"
        );
        assert!(
            prompt.contains("a sprig of green fern, partly behind"),
            "{prompt}"
        );
        assert!(prompt.contains("rough jute cloth <paper_1>"), "{prompt}");
    }
}
