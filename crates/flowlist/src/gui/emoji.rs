//! A compact emoji catalogue for the icon picker. Search matches the name,
//! keywords or the glyph itself, and the picker also accepts any emoji typed
//! into its search field.

pub struct Emoji {
    pub glyph: &'static str,
    pub name: &'static str,
    pub keywords: &'static str,
}

pub const ALL: &[Emoji] = &[
    Emoji {
        glyph: "🏃",
        name: "Running",
        keywords: "run runner sprint sport exercise move",
    },
    Emoji {
        glyph: "🚶",
        name: "Walking",
        keywords: "walk walking move",
    },
    Emoji {
        glyph: "🧘",
        name: "Meditating",
        keywords: "meditate yoga calm focus",
    },
    Emoji {
        glyph: "💪",
        name: "Muscle",
        keywords: "strong gym workout health",
    },
    Emoji {
        glyph: "🧠",
        name: "Brain",
        keywords: "think mind idea smart",
    },
    Emoji {
        glyph: "👀",
        name: "Eyes",
        keywords: "look watch review",
    },
    Emoji {
        glyph: "🙌",
        name: "Celebrate",
        keywords: "done win yay celebrate",
    },
    Emoji {
        glyph: "👏",
        name: "Clap",
        keywords: "applause good job",
    },
    Emoji {
        glyph: "👍",
        name: "Thumbs up",
        keywords: "yes approve good",
    },
    Emoji {
        glyph: "👎",
        name: "Thumbs down",
        keywords: "no reject bad",
    },
    Emoji {
        glyph: "🤝",
        name: "Handshake",
        keywords: "deal agree meeting",
    },
    Emoji {
        glyph: "🙏",
        name: "Thanks",
        keywords: "please thanks pray",
    },
    Emoji {
        glyph: "✌️",
        name: "Peace",
        keywords: "peace victory",
    },
    Emoji {
        glyph: "👋",
        name: "Wave",
        keywords: "hello goodbye hi",
    },
    Emoji {
        glyph: "😀",
        name: "Smile",
        keywords: "happy smile",
    },
    Emoji {
        glyph: "😄",
        name: "Happy",
        keywords: "happy joy",
    },
    Emoji {
        glyph: "😂",
        name: "Laugh",
        keywords: "funny laugh lol",
    },
    Emoji {
        glyph: "🙂",
        name: "Slight smile",
        keywords: "ok fine",
    },
    Emoji {
        glyph: "😉",
        name: "Wink",
        keywords: "joke wink",
    },
    Emoji {
        glyph: "😊",
        name: "Blush",
        keywords: "warm happy",
    },
    Emoji {
        glyph: "😍",
        name: "Love",
        keywords: "love heart eyes",
    },
    Emoji {
        glyph: "🤔",
        name: "Thinking",
        keywords: "think question maybe",
    },
    Emoji {
        glyph: "😎",
        name: "Cool",
        keywords: "cool shades",
    },
    Emoji {
        glyph: "😴",
        name: "Sleeping",
        keywords: "sleep tired rest",
    },
    Emoji {
        glyph: "🤯",
        name: "Mind blown",
        keywords: "wow shock",
    },
    Emoji {
        glyph: "🥳",
        name: "Party",
        keywords: "party celebrate birthday",
    },
    Emoji {
        glyph: "😭",
        name: "Crying",
        keywords: "sad cry",
    },
    Emoji {
        glyph: "😤",
        name: "Determined",
        keywords: "angry determined",
    },
    Emoji {
        glyph: "🫶",
        name: "Heart hands",
        keywords: "love care",
    },
    Emoji {
        glyph: "💼",
        name: "Briefcase",
        keywords: "work office job business",
    },
    Emoji {
        glyph: "🧑‍💻",
        name: "Developer",
        keywords: "code work laptop programmer",
    },
    Emoji {
        glyph: "🖥️",
        name: "Desktop",
        keywords: "computer screen work",
    },
    Emoji {
        glyph: "💻",
        name: "Laptop",
        keywords: "computer work code",
    },
    Emoji {
        glyph: "⌨️",
        name: "Keyboard",
        keywords: "type write input",
    },
    Emoji {
        glyph: "🖱️",
        name: "Mouse",
        keywords: "computer click",
    },
    Emoji {
        glyph: "📱",
        name: "Phone",
        keywords: "mobile call device",
    },
    Emoji {
        glyph: "☎️",
        name: "Telephone",
        keywords: "call phone",
    },
    Emoji {
        glyph: "📧",
        name: "Email",
        keywords: "mail message inbox",
    },
    Emoji {
        glyph: "✉️",
        name: "Envelope",
        keywords: "mail letter message",
    },
    Emoji {
        glyph: "📝",
        name: "Memo",
        keywords: "note write task",
    },
    Emoji {
        glyph: "✏️",
        name: "Pencil",
        keywords: "write edit draft",
    },
    Emoji {
        glyph: "🖊️",
        name: "Pen",
        keywords: "write sign",
    },
    Emoji {
        glyph: "📌",
        name: "Pin",
        keywords: "pin important",
    },
    Emoji {
        glyph: "📎",
        name: "Paperclip",
        keywords: "attach file",
    },
    Emoji {
        glyph: "📁",
        name: "Folder",
        keywords: "files organize",
    },
    Emoji {
        glyph: "📂",
        name: "Open folder",
        keywords: "files organize",
    },
    Emoji {
        glyph: "🗂️",
        name: "Dividers",
        keywords: "files archive organize",
    },
    Emoji {
        glyph: "📊",
        name: "Bar chart",
        keywords: "stats report data",
    },
    Emoji {
        glyph: "📈",
        name: "Up chart",
        keywords: "growth stats report",
    },
    Emoji {
        glyph: "📉",
        name: "Down chart",
        keywords: "loss stats report",
    },
    Emoji {
        glyph: "🧾",
        name: "Receipt",
        keywords: "bill invoice money",
    },
    Emoji {
        glyph: "💰",
        name: "Money bag",
        keywords: "money budget finance",
    },
    Emoji {
        glyph: "💳",
        name: "Card",
        keywords: "payment money",
    },
    Emoji {
        glyph: "🏦",
        name: "Bank",
        keywords: "money finance",
    },
    Emoji {
        glyph: "⚖️",
        name: "Scales",
        keywords: "law balance decide",
    },
    Emoji {
        glyph: "🔧",
        name: "Wrench",
        keywords: "fix tool repair",
    },
    Emoji {
        glyph: "🔨",
        name: "Hammer",
        keywords: "build tool",
    },
    Emoji {
        glyph: "🛠️",
        name: "Tools",
        keywords: "fix build repair",
    },
    Emoji {
        glyph: "⚙️",
        name: "Gear",
        keywords: "settings config",
    },
    Emoji {
        glyph: "🧪",
        name: "Test tube",
        keywords: "science experiment",
    },
    Emoji {
        glyph: "🔬",
        name: "Microscope",
        keywords: "science research",
    },
    Emoji {
        glyph: "🎓",
        name: "Graduation",
        keywords: "study school learn",
    },
    Emoji {
        glyph: "📚",
        name: "Books",
        keywords: "read study library",
    },
    Emoji {
        glyph: "📖",
        name: "Open book",
        keywords: "read study",
    },
    Emoji {
        glyph: "🗞️",
        name: "Newspaper",
        keywords: "news read",
    },
    Emoji {
        glyph: "🗓️",
        name: "Calendar",
        keywords: "date schedule plan",
    },
    Emoji {
        glyph: "⏰",
        name: "Alarm",
        keywords: "time reminder wake",
    },
    Emoji {
        glyph: "⏳",
        name: "Hourglass",
        keywords: "time wait deadline",
    },
    Emoji {
        glyph: "⌛",
        name: "Hourglass done",
        keywords: "time deadline",
    },
    Emoji {
        glyph: "🚀",
        name: "Rocket",
        keywords: "launch ship fast",
    },
    Emoji {
        glyph: "🎯",
        name: "Target",
        keywords: "goal focus aim",
    },
    Emoji {
        glyph: "🏆",
        name: "Trophy",
        keywords: "win award goal",
    },
    Emoji {
        glyph: "🥇",
        name: "Gold medal",
        keywords: "win first award",
    },
    Emoji {
        glyph: "🏠",
        name: "Home",
        keywords: "house home",
    },
    Emoji {
        glyph: "🛋️",
        name: "Sofa",
        keywords: "home rest relax",
    },
    Emoji {
        glyph: "🛏️",
        name: "Bed",
        keywords: "sleep home rest",
    },
    Emoji {
        glyph: "🚿",
        name: "Shower",
        keywords: "bath home",
    },
    Emoji {
        glyph: "🧹",
        name: "Broom",
        keywords: "clean home chores",
    },
    Emoji {
        glyph: "🧺",
        name: "Basket",
        keywords: "laundry home chores",
    },
    Emoji {
        glyph: "🪴",
        name: "Plant",
        keywords: "home garden",
    },
    Emoji {
        glyph: "🕯️",
        name: "Candle",
        keywords: "calm home",
    },
    Emoji {
        glyph: "🔑",
        name: "Key",
        keywords: "access home",
    },
    Emoji {
        glyph: "🚪",
        name: "Door",
        keywords: "home enter",
    },
    Emoji {
        glyph: "🧸",
        name: "Teddy",
        keywords: "toy child",
    },
    Emoji {
        glyph: "🐶",
        name: "Dog",
        keywords: "pet animal",
    },
    Emoji {
        glyph: "🐱",
        name: "Cat",
        keywords: "pet animal",
    },
    Emoji {
        glyph: "🌱",
        name: "Seedling",
        keywords: "grow garden nature",
    },
    Emoji {
        glyph: "🌿",
        name: "Herb",
        keywords: "plant nature",
    },
    Emoji {
        glyph: "🌳",
        name: "Tree",
        keywords: "nature garden",
    },
    Emoji {
        glyph: "🌵",
        name: "Cactus",
        keywords: "nature plant",
    },
    Emoji {
        glyph: "🌸",
        name: "Blossom",
        keywords: "flower nature",
    },
    Emoji {
        glyph: "🌻",
        name: "Sunflower",
        keywords: "flower nature",
    },
    Emoji {
        glyph: "🌈",
        name: "Rainbow",
        keywords: "color nature",
    },
    Emoji {
        glyph: "☀️",
        name: "Sun",
        keywords: "day light weather",
    },
    Emoji {
        glyph: "🌙",
        name: "Moon",
        keywords: "night sleep",
    },
    Emoji {
        glyph: "⭐",
        name: "Star",
        keywords: "favorite important",
    },
    Emoji {
        glyph: "✨",
        name: "Sparkles",
        keywords: "new special magic",
    },
    Emoji {
        glyph: "🔥",
        name: "Fire",
        keywords: "hot urgent",
    },
    Emoji {
        glyph: "❄️",
        name: "Snowflake",
        keywords: "cold winter",
    },
    Emoji {
        glyph: "🌊",
        name: "Wave",
        keywords: "water sea",
    },
    Emoji {
        glyph: "🏔️",
        name: "Mountain",
        keywords: "nature travel",
    },
    Emoji {
        glyph: "☕",
        name: "Coffee",
        keywords: "drink break morning",
    },
    Emoji {
        glyph: "🍵",
        name: "Tea",
        keywords: "drink calm",
    },
    Emoji {
        glyph: "🥤",
        name: "Cup",
        keywords: "drink",
    },
    Emoji {
        glyph: "🍎",
        name: "Apple",
        keywords: "food fruit",
    },
    Emoji {
        glyph: "🍌",
        name: "Banana",
        keywords: "food fruit",
    },
    Emoji {
        glyph: "🍇",
        name: "Grapes",
        keywords: "food fruit",
    },
    Emoji {
        glyph: "🍓",
        name: "Strawberry",
        keywords: "food fruit",
    },
    Emoji {
        glyph: "🍋",
        name: "Lemon",
        keywords: "food fruit",
    },
    Emoji {
        glyph: "🥑",
        name: "Avocado",
        keywords: "food healthy",
    },
    Emoji {
        glyph: "🥕",
        name: "Carrot",
        keywords: "food healthy",
    },
    Emoji {
        glyph: "🍞",
        name: "Bread",
        keywords: "food",
    },
    Emoji {
        glyph: "🧀",
        name: "Cheese",
        keywords: "food",
    },
    Emoji {
        glyph: "🥚",
        name: "Egg",
        keywords: "food",
    },
    Emoji {
        glyph: "🍕",
        name: "Pizza",
        keywords: "food",
    },
    Emoji {
        glyph: "🍔",
        name: "Burger",
        keywords: "food",
    },
    Emoji {
        glyph: "🌮",
        name: "Taco",
        keywords: "food",
    },
    Emoji {
        glyph: "🍣",
        name: "Sushi",
        keywords: "food",
    },
    Emoji {
        glyph: "🍜",
        name: "Noodles",
        keywords: "food",
    },
    Emoji {
        glyph: "🍰",
        name: "Cake",
        keywords: "food birthday",
    },
    Emoji {
        glyph: "🍪",
        name: "Cookie",
        keywords: "food snack",
    },
    Emoji {
        glyph: "🍫",
        name: "Chocolate",
        keywords: "food snack",
    },
    Emoji {
        glyph: "🍿",
        name: "Popcorn",
        keywords: "movie snack",
    },
    Emoji {
        glyph: "🥗",
        name: "Salad",
        keywords: "food healthy",
    },
    Emoji {
        glyph: "🍺",
        name: "Beer",
        keywords: "drink",
    },
    Emoji {
        glyph: "🍷",
        name: "Wine",
        keywords: "drink",
    },
    Emoji {
        glyph: "✈️",
        name: "Plane",
        keywords: "travel flight",
    },
    Emoji {
        glyph: "🚗",
        name: "Car",
        keywords: "travel drive",
    },
    Emoji {
        glyph: "🚕",
        name: "Taxi",
        keywords: "travel drive",
    },
    Emoji {
        glyph: "🚲",
        name: "Bike",
        keywords: "travel cycle",
    },
    Emoji {
        glyph: "🚆",
        name: "Train",
        keywords: "travel commute",
    },
    Emoji {
        glyph: "🚌",
        name: "Bus",
        keywords: "travel commute",
    },
    Emoji {
        glyph: "🗺️",
        name: "Map",
        keywords: "travel plan",
    },
    Emoji {
        glyph: "🧭",
        name: "Compass",
        keywords: "travel direction",
    },
    Emoji {
        glyph: "🏖️",
        name: "Beach",
        keywords: "travel holiday",
    },
    Emoji {
        glyph: "🏕️",
        name: "Camping",
        keywords: "travel holiday",
    },
    Emoji {
        glyph: "🏞️",
        name: "Park",
        keywords: "nature travel",
    },
    Emoji {
        glyph: "🏙️",
        name: "City",
        keywords: "travel work",
    },
    Emoji {
        glyph: "🎨",
        name: "Art",
        keywords: "design paint creative",
    },
    Emoji {
        glyph: "🎬",
        name: "Clapper",
        keywords: "film video creative",
    },
    Emoji {
        glyph: "🎵",
        name: "Music",
        keywords: "song audio",
    },
    Emoji {
        glyph: "🎧",
        name: "Headphones",
        keywords: "music focus",
    },
    Emoji {
        glyph: "🎸",
        name: "Guitar",
        keywords: "music",
    },
    Emoji {
        glyph: "🎮",
        name: "Game",
        keywords: "play fun",
    },
    Emoji {
        glyph: "🎲",
        name: "Dice",
        keywords: "random game",
    },
    Emoji {
        glyph: "🧩",
        name: "Puzzle",
        keywords: "solve piece",
    },
    Emoji {
        glyph: "❤️",
        name: "Heart",
        keywords: "love favorite",
    },
    Emoji {
        glyph: "🧡",
        name: "Orange heart",
        keywords: "love",
    },
    Emoji {
        glyph: "💛",
        name: "Yellow heart",
        keywords: "love",
    },
    Emoji {
        glyph: "💚",
        name: "Green heart",
        keywords: "love",
    },
    Emoji {
        glyph: "💙",
        name: "Blue heart",
        keywords: "love",
    },
    Emoji {
        glyph: "💜",
        name: "Purple heart",
        keywords: "love",
    },
    Emoji {
        glyph: "🖤",
        name: "Black heart",
        keywords: "love",
    },
    Emoji {
        glyph: "✅",
        name: "Check",
        keywords: "done complete yes",
    },
    Emoji {
        glyph: "❌",
        name: "Cross",
        keywords: "no cancel wrong",
    },
    Emoji {
        glyph: "❗",
        name: "Exclamation",
        keywords: "important urgent",
    },
    Emoji {
        glyph: "❓",
        name: "Question",
        keywords: "help ask",
    },
    Emoji {
        glyph: "⚠️",
        name: "Warning",
        keywords: "careful risk",
    },
    Emoji {
        glyph: "♻️",
        name: "Recycle",
        keywords: "repeat green",
    },
    Emoji {
        glyph: "🔒",
        name: "Lock",
        keywords: "private secure",
    },
    Emoji {
        glyph: "🔓",
        name: "Unlock",
        keywords: "open secure",
    },
    Emoji {
        glyph: "🔔",
        name: "Bell",
        keywords: "reminder notify",
    },
    Emoji {
        glyph: "🔕",
        name: "Muted bell",
        keywords: "quiet notify",
    },
    Emoji {
        glyph: "💡",
        name: "Idea",
        keywords: "idea light bulb",
    },
    Emoji {
        glyph: "🔍",
        name: "Search",
        keywords: "find magnify",
    },
    Emoji {
        glyph: "🩺",
        name: "Stethoscope",
        keywords: "health doctor",
    },
    Emoji {
        glyph: "💊",
        name: "Pill",
        keywords: "health medicine",
    },
    Emoji {
        glyph: "🏋️",
        name: "Weightlifting",
        keywords: "gym sport health",
    },
    Emoji {
        glyph: "🚴",
        name: "Cycling",
        keywords: "bike sport",
    },
    Emoji {
        glyph: "🏊",
        name: "Swimming",
        keywords: "sport water",
    },
    Emoji {
        glyph: "⚽",
        name: "Football",
        keywords: "sport ball",
    },
    Emoji {
        glyph: "🏀",
        name: "Basketball",
        keywords: "sport ball",
    },
    Emoji {
        glyph: "🎾",
        name: "Tennis",
        keywords: "sport ball",
    },
    Emoji {
        glyph: "🏓",
        name: "Ping pong",
        keywords: "sport",
    },
    Emoji {
        glyph: "🥊",
        name: "Boxing",
        keywords: "sport fight",
    },
    Emoji {
        glyph: "🎳",
        name: "Bowling",
        keywords: "sport",
    },
    Emoji {
        glyph: "🎿",
        name: "Skiing",
        keywords: "sport winter",
    },
];
