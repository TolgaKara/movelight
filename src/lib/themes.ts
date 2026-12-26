// Names and explanations for the themes of the Lichess puzzles.

export interface ThemeText {
  name: string;
  /** One sentence for somebody who meets the idea for the first time. */
  idea: string;
}

export const EVERYTHING = "mix";

const MOTIFS = {
  fork: { name: "Fork", idea: "One piece attacks two or more at the same time." },
  pin: {
    name: "Pin",
    idea: "A piece cannot move without exposing a more valuable one behind it.",
  },
  skewer: {
    name: "Skewer",
    idea: "A valuable piece has to step aside, and the one behind it falls.",
  },
  discoveredAttack: {
    name: "Discovered attack",
    idea: "A piece moves away and opens the line for another one.",
  },
  discoveredCheck: {
    name: "Discovered check",
    idea: "A piece moves away, and the one behind it gives check.",
  },
  doubleCheck: {
    name: "Double check",
    idea: "Two pieces give check at once, so the king has to move.",
  },
  hangingPiece: {
    name: "Hanging piece",
    idea: "A piece without protection can be taken.",
  },
  trappedPiece: {
    name: "Trapped piece",
    idea: "A piece has no safe square left to go to.",
  },
  deflection: {
    name: "Deflection",
    idea: "A defender is lured away from the duty it has to do.",
  },
  attraction: {
    name: "Attraction",
    idea: "A piece is lured to a square where the next blow hits it.",
  },
  capturingDefender: {
    name: "Removing the defender",
    idea: "First the protector is taken, then what it protected.",
  },
  sacrifice: { name: "Sacrifice", idea: "Material is given up now to win more later." },
  intermezzo: {
    name: "In-between move",
    idea: "Before the expected move comes another one that has to be answered.",
  },
  clearance: {
    name: "Clearance",
    idea: "A piece makes room on a square or a line for another one.",
  },
  interference: {
    name: "Interference",
    idea: "A piece steps between two others and cuts their connection.",
  },
  xRayAttack: {
    name: "X-ray",
    idea: "A piece attacks or protects through another one.",
  },
  quietMove: {
    name: "Quiet move",
    idea: "Neither check nor capture, but a threat that cannot be stopped.",
  },
  defensiveMove: {
    name: "Defence",
    idea: "One precise move is needed to hold the position.",
  },
  zugzwang: {
    name: "Zugzwang",
    idea: "Every move that the opponent has makes things worse.",
  },
  collinearMove: {
    name: "Along the line",
    idea: "A piece slides along the very line on which it is attacked.",
  },
} satisfies Record<string, ThemeText>;

const ATTACKS = {
  kingsideAttack: {
    name: "Attack on the kingside",
    idea: "The king has castled short, and the attack goes there.",
  },
  queensideAttack: {
    name: "Attack on the queenside",
    idea: "The king has castled long, and the attack goes there.",
  },
  attackingF2F7: {
    name: "Attack on f2 or f7",
    idea: "At the start only the king protects this pawn.",
  },
  exposedKing: {
    name: "Exposed king",
    idea: "A king with few defenders invites tactics.",
  },
  advancedPawn: {
    name: "Advanced pawn",
    idea: "A pawn deep in enemy territory decides the game.",
  },
  promotion: { name: "Promotion", idea: "A pawn reaches the last rank." },
  underPromotion: {
    name: "Underpromotion",
    idea: "A knight, rook or bishop is better than a new queen.",
  },
  enPassant: { name: "En passant", idea: "A pawn is taken in passing." },
  castling: { name: "Castling", idea: "Castling itself is the winning move." },
} satisfies Record<string, ThemeText>;

const PHASES = {
  opening: { name: "Opening", idea: "Tactics from the first moves of a game." },
  middlegame: {
    name: "Middlegame",
    idea: "Tactics with most of the pieces on the board.",
  },
  endgame: { name: "Endgame", idea: "Tactics with few pieces left." },
  pawnEndgame: { name: "Pawn endgame", idea: "Only kings and pawns are left." },
  rookEndgame: { name: "Rook endgame", idea: "Only rooks and pawns are left." },
  bishopEndgame: { name: "Bishop endgame", idea: "Only bishops and pawns are left." },
  knightEndgame: { name: "Knight endgame", idea: "Only knights and pawns are left." },
  queenEndgame: { name: "Queen endgame", idea: "Only queens and pawns are left." },
  queenRookEndgame: {
    name: "Queen and rook endgame",
    idea: "Only queens, rooks and pawns are left.",
  },
} satisfies Record<string, ThemeText>;

const MATES = {
  mate: { name: "Any checkmate", idea: "The solution ends in checkmate." },
  mateIn1: { name: "Mate in 1", idea: "One move ends the game." },
  mateIn2: { name: "Mate in 2", idea: "Checkmate comes with the second move." },
  mateIn3: { name: "Mate in 3", idea: "Checkmate comes with the third move." },
  mateIn4: { name: "Mate in 4", idea: "Checkmate comes with the fourth move." },
  mateIn5: { name: "Mate in 5 or more", idea: "A long way to checkmate." },
} satisfies Record<string, ThemeText>;

/** Checkmates that have a name, with the simplest position that shows the pattern. */
export const PATTERNS = {
  backRankMate: {
    name: "Back rank mate",
    idea: "The king is shut in behind its own pawns, and a rook strikes on the last rank.",
    example: "4R1k1/5ppp/8/8/8/8/8/6K1 b - - 0 1",
  },
  smotheredMate: {
    name: "Smothered mate",
    idea: "A knight gives mate to a king that its own pieces surround.",
    example: "6rk/5Npp/8/8/8/8/8/6K1 b - - 0 1",
  },
  operaMate: {
    name: "Opera mate",
    idea: "A rook on the last rank, protected by a bishop from afar.",
    example: "3Rkb2/5p2/8/6B1/8/8/8/6K1 b - - 0 1",
  },
  anastasiaMate: {
    name: "Anastasia's mate",
    idea: "A knight takes the way out, and a rook gives mate at the edge.",
    example: "8/4N1pk/8/7R/8/8/8/6K1 b - - 0 1",
  },
  arabianMate: {
    name: "Arabian mate",
    idea: "A rook next to the king in the corner, protected by a knight.",
    example: "7k/7R/5N2/8/8/8/8/6K1 b - - 0 1",
  },
  bodenMate: {
    name: "Boden's mate",
    idea: "Two bishops cross their diagonals in front of the king.",
    example: "2kr4/3p4/B7/8/5B2/8/8/6K1 b - - 0 1",
  },
  doubleBishopMate: {
    name: "Double bishop mate",
    idea: "Two bishops side by side cover neighbouring diagonals.",
    example: "6bk/8/8/4B3/4B3/8/8/6K1 b - - 0 1",
  },
  pillsburysMate: {
    name: "Pillsbury's mate",
    idea: "A rook gives mate on the open file while a bishop guards the corner.",
    example: "5rk1/5p1p/5B2/8/8/8/8/K5R1 b - - 0 1",
  },
  morphysMate: {
    name: "Morphy's mate",
    idea: "A bishop gives mate in the corner while a rook guards the file.",
    example: "5r1k/5p1p/5B2/8/8/8/8/K5R1 b - - 0 1",
  },
  cornerMate: {
    name: "Corner mate",
    idea: "A rook holds the king in the corner until a knight gives mate.",
    example: "7k/5N1p/8/8/8/8/8/K5R1 b - - 0 1",
  },
  hookMate: {
    name: "Hook mate",
    idea: "Pawn protects knight, knight protects rook, and the rook gives mate.",
    example: "4R3/4kp2/5N2/4P3/8/8/8/6K1 b - - 0 1",
  },
  vukovicMate: {
    name: "Vuković's mate",
    idea: "A protected rook gives mate while a knight covers both ways out.",
    example: "4k3/4R3/3PN3/8/8/8/8/6K1 b - - 0 1",
  },
  epauletteMate: {
    name: "Epaulette mate",
    idea: "The king's own rooks sit on its shoulders and block the way.",
    example: "3rkr2/8/4Q3/8/8/8/8/6K1 b - - 0 1",
  },
  swallowstailMate: {
    name: "Swallow's tail mate",
    idea: "The queen stands in front of the king, whose own pieces block the way back.",
    example: "3r1r2/4k3/4Q3/3P4/8/8/8/6K1 b - - 0 1",
  },
  dovetailMate: {
    name: "Dovetail mate",
    idea: "The queen touches the king diagonally, and its own pieces fill the last gaps.",
    example: "4r3/3pk3/5Q2/6P1/8/8/8/6K1 b - - 0 1",
  },
  killBoxMate: {
    name: "Kill box mate",
    idea: "Queen and rook lock the king into a box of three by three squares.",
    example: "8/8/5Q2/7k/7R/8/8/6K1 b - - 0 1",
  },
  triangleMate: {
    name: "Triangle mate",
    idea: "Queen and rook protect each other and form a triangle with the king.",
    example: "6k1/5Q1R/8/8/8/8/8/6K1 b - - 0 1",
  },
  blindSwineMate: {
    name: "Blind swine mate",
    idea: "Two rooks next to each other on the seventh rank.",
    example: "5rk1/6RR/8/8/8/8/8/6K1 b - - 0 1",
  },
  balestraMate: {
    name: "Balestra mate",
    idea: "A bishop gives mate while the queen covers every way out.",
    example: "2k5/8/B2Q4/8/8/8/8/6K1 b - - 0 1",
  },
} satisfies Record<string, ThemeText & { example: string }>;

export type Pattern = keyof typeof PATTERNS;

/** For the menu of the tactics screen. */
export const THEME_GROUPS: { name: string; themes: Record<string, ThemeText> }[] = [
  { name: "Ideas", themes: MOTIFS },
  { name: "Attack", themes: ATTACKS },
  { name: "Checkmate", themes: MATES },
  { name: "Phase of the game", themes: PHASES },
];

const TEXTS: Partial<Record<string, ThemeText>> = {
  [EVERYTHING]: { name: "Everything", idea: "All themes in a random mix." },
  ...MOTIFS,
  ...ATTACKS,
  ...MATES,
  ...PHASES,
  ...PATTERNS,
};

export function themeText(key: string): ThemeText {
  return TEXTS[key] ?? { name: key, idea: "" };
}

/** The most telling themes of a puzzle come first, its phase and length are left out. */
export function tellingThemes(keys: readonly string[]): string[] {
  const order = [
    ...Object.keys(PATTERNS),
    ...Object.keys(MOTIFS),
    ...Object.keys(ATTACKS),
  ];
  return keys
    .filter((key) => order.includes(key))
    .sort((a, b) => order.indexOf(a) - order.indexOf(b));
}

/** `mateIn3` means three moves. */
export function mateLength(keys: readonly string[]): number | null {
  const key = keys.find((one) => /^mateIn\d$/.test(one));
  return key ? Number(key.slice(-1)) : null;
}
