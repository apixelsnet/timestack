// The companion: four pixel sprites (Tick the cat, Sprout the flower, Bit
// the blob, Hoot the owl), each drawn as one box-shadow per pixel on a 24 x 22
// grid. Pure: a kind, a pose and a tick give the pixels, so tests can check
// every frame.
// Feature doc: docs/features/37-progress.md

export type CompanionKind = 'cat' | 'sprout' | 'blob' | 'owl';
export type Pose = 'idle' | 'focus' | 'celebrate' | 'rest';
export const KINDS: { id: CompanionKind; name: string; what: string }[] = [
  { id: 'cat', name: 'Tick', what: 'a calico cat' },
  { id: 'sprout', name: 'Sprout', what: 'a flower' },
  { id: 'blob', name: 'Bit', what: 'a blob' },
  { id: 'owl', name: 'Hoot', what: 'an owl' },
];
export const GRID = { w: 24, h: 22 } as const;

type Map16 = string[];
type Extra = [number, number, string][];
type Fx = [keyof typeof FX, number, number][];
interface Frame { map: Map16; extra?: Extra; dy?: number; fx?: Fx }

const mirror = (rows: string[]) => rows.map((r) => r + [...r].reverse().join(''));
const swap = (base: Map16, repl: Record<number, string>) => base.map((r, i) => (repl[i] !== undefined ? mirror([repl[i]])[0] : r));
const shift = (rows: Map16, upTo: number, dx: number) =>
  rows.map((r, i) => (i > upTo || dx === 0 ? r : dx > 0 ? '.'.repeat(dx) + r.slice(0, r.length - dx) : r.slice(-dx) + '.'.repeat(-dx)));

const PAL: Record<CompanionKind | 'fx', Record<string, string>> = {
  cat: { K: '#3A2A22', W: '#FFFFFF', C: '#C98A55', c: '#7A4A2A', P: '#F6B8C8', B: '#F6A5B5', E: '#1E1E1E', w: '#3A2A22' },
  sprout: { D: '#5A4632', P: '#F5B5AE', p: '#FAD0CB', r: '#EC9D95', F: '#F8E3B5', W: '#FFFFFF', E: '#3A2A22', K: '#3A2A22', S: '#8CC7A5', L: '#A8D8BC', l: '#6FAE8C', s: '#DDEFE3', c: '#B08A5A' },
  blob: { K: '#2B2B2B', H: '#FFFFFF', E: '#1B1B1B', M: '#1B1B1B' },
  owl: { K: '#5B3F33', B: '#A47A60', D: '#8A6450', F: '#F3E6D3', E: '#2B2220', W: '#FFFFFF', Y: '#F5B942', O: '#E89A3C', R: '#F2A0A0' },
  fx: { G: '#7A7574', s: '#E0B04A', Z: '#7A7574', Y: '#F2C94C', W: '#FFFFFF' },
};

// Tick: a white calico, 18 x 18, with a curled tail and whiskers on one side.
const CAT = mirror([
  '..K......', '..KK.....', '..KPK....', '..KPCKKKK', '.KCPCCCcc', '.KCCCCWWc', 'KCCCWWWWW', 'KCWWWWWWW', 'KWWWEEWWW',
  'KWWWEEWWW', 'KWBBWWWWK', 'KWWWWWKWK', '.KWWWWWKW', '..KKWWWWW', '..KCWWWWW', '..KCWKWWK', '..KCWKWWK', '..KKKKKKK',
]);
const CAT_SHUT = swap(CAT, { 8: 'KWWWWWWWW', 9: 'KWWWKKWWW' });
const CAT_FOCUS = swap(CAT, { 8: 'KWWWKKWWW', 9: 'KWWWEEWWW' });
const CAT_HAPPY = swap(CAT, { 8: 'KWWWKKWWW', 9: 'KWWKWWKWW' });
const WHISK: Extra = [[-1, 10, 'w'], [-2, 10, 'w'], [-1, 12, 'w'], [-2, 13, 'w']];
const TAIL_A: Extra = [[16, 16, 'C'], [16, 15, 'C'], [17, 15, 'C'], [17, 14, 'C'], [18, 14, 'C'], [18, 13, 'C'], [18, 12, 'C'], [19, 12, 'C'], [19, 11, 'c'], [18, 11, 'c']];
const TAIL_B: Extra = [[16, 16, 'C'], [17, 16, 'C'], [17, 15, 'C'], [18, 15, 'C'], [19, 15, 'C'], [19, 14, 'C'], [20, 14, 'c'], [20, 13, 'c']];

// Sprout: a pink flower with a zigzag edge and a round smiling face, on two
// leaves and a patch of ground. 16 x 20; it grows from a seed to a bloom.
const HEAD: Record<number, string> = {
  0: '....DD.D', 1: '..DDPPDP', 2: '.DPppPPP', 3: 'DPPPPDDD', 4: '.DPPDFEF', 5: 'DPPDWFEF',
  6: '.DPDFKFF', 7: 'DPPDFFKK', 8: '.DPPDFFF', 9: 'DrrPPDDD', 10: '.DDPPDPP', 11: '...DD.DD',
};
const HEAD_SHUT = { ...HEAD, 4: '.DPPDFFF', 5: 'DPPDWFKF' };
const FACE_FIX: Extra = [[11, 5, 'F']];
const LEAVES = { 12: '......DS', 13: '..DDD.DS', 14: '.DLLLDDS', 15: '.DLllLDS', 16: '..DDLLDS', 17: '....DDDS' };
const GROUND = { 18: '.sssssDD', 19: '...sssss' };
const BARE = { 18: '.sssssss', 19: '...sssss' };
const STEM_TOP = { 10: '......DD', 11: '......DS' };
const STAGES: Record<number, string>[] = [
  { 17: '.......c', ...BARE },
  { 15: '......DD', 16: '.....DDS', 17: '......DS', ...GROUND },
  { ...STEM_TOP, ...LEAVES, ...GROUND },
  { ...STEM_TOP, ...LEAVES, ...GROUND, 6: '......DD', 7: '.....DPp', 8: '.....DPP', 9: '......DD' },
  { ...HEAD, ...LEAVES, ...GROUND },
];
function flower(stage: number, sway: number, shut: boolean): Map16 {
  const st = Math.max(0, Math.min(4, Math.floor(stage)));
  const rows = st === 4 && shut ? { ...STAGES[4], ...HEAD_SHUT } : STAGES[st];
  return shift(mirror(Array.from({ length: 20 }, (_, i) => rows[i] ?? '........')), 11, sway);
}

// Bit: a blob in the color of the space that is showing.
const BLOB = mirror([
  '........', '........', '........', '........', '........', '.....KKK', '...KKCCC', '..KCCCCC',
  '..KCHCCC', '.KCCCCCC', '.KCCCECC', '.KCCCECC', '.KCCCCCC', '.KCCCCMM', '.KCCCCCC', '..KKKKKK',
]);
const BLOB_SHUT = swap(BLOB, { 10: '.KCCCCCC', 11: '.KCCCKCC' });
const SQUASH = mirror([
  '........', '........', '........', '........', '........', '........', '....KKKK', '..KKCCCC',
  '.KCHCCCC', '.KCCCCCC', 'KCCCCECC', 'KCCCCECC', 'KCCCCCCC', 'KCCCCCMM', 'KCCCCCCC', '.KKKKKKK',
]);
const SQUASH_SHUT = swap(SQUASH, { 10: 'KCCCCCCC', 11: 'KCCCCKCC' });
const SHINE: Extra = [[11, 8, 'C']];
const SHINE_SQUASH: Extra = [[12, 8, 'C']];

// Hoot: a round owl with big shiny eyes in pale face discs.
const OWL = mirror([
  '.K......', '.KK.....', '.KBKKKKK', 'KBBBBBBB', 'KBFFFFBB', 'KBFWEFBB', 'KBFEEFBB', 'KBFFFFBY',
  'KBRBBBBB', 'KDBFFFFF', 'KDBFFFFF', 'KDBFFFFF', '.KDBFFFF', '..KBBBBB', '...KKKKK', '....O.O.',
]);
const OWL_LIGHT: Extra = [[11, 5, 'W'], [12, 5, 'E']];
const OWL_SHUT = swap(OWL, { 5: 'KBFFFFBB', 6: 'KBFKKFBB' });
const OWL_HAPPY = swap(OWL, { 5: 'KBFKKFBB', 6: 'KBKFFKBB' });
const OWL_FOCUS = swap(OWL, { 5: 'KBFFFFBB', 6: 'KBFWEFBB', 7: 'KBFEEFBY' });
const OWL_FOCUS_LIGHT: Extra = [[11, 6, 'W'], [12, 6, 'E']];
const WINGS: Extra = [[-1, 9, 'D'], [-1, 10, 'D'], [-2, 8, 'D'], [16, 9, 'D'], [16, 10, 'D'], [17, 8, 'D']];

const FX = {
  hgA: ['GGGGG', 'GsssG', '.GsG.', '..s..', '.G.G.', 'G...G', 'GGGGG'],
  hgB: ['GGGGG', 'G...G', '.G.G.', '..s..', '.GsG.', 'GsssG', 'GGGGG'],
  z: ['ZZZ', '.Z.', 'ZZZ'],
  Z: ['ZZZZ', '..Z.', '.Z..', 'ZZZZ'],
  spB: ['..Y..', '..Y..', 'YYWYY', '..Y..', '..Y..'],
  spS: ['.Y.', 'YWY', '.Y.'],
};
const JUMP = [0, -1, -2, -3, -3, -2, -1, 0, 0, 0];
const blinking = (t: number) => t % 40 >= 36 && t % 40 < 38;
const sand = (t: number): keyof typeof FX => (Math.floor(t / 8) % 2 ? 'hgB' : 'hgA');
const phase3 = (t: number) => Math.floor(t / 3) % 2;
const phaseZ = (t: number) => Math.floor(t / 6) % 3;

/** Where each kind sits on the grid, and where its effects go so they never cover it. */
interface Spot { at: [number, number]; hourglass: (t: number) => Fx; sparkles: (t: number) => Fx; zzz: (t: number) => Fx }
const SPOT: Record<'cat' | 'sprout' | 'other', Spot> = {
  cat: {
    at: [2, 4],
    hourglass: (t) => [[sand(t), 19, 0]],
    sparkles: (t) => (phase3(t) ? [['spB', 0, 0], ['spS', 21, 6]] : [['spS', 0, 2], ['spB', 19, 0]]),
    zzz: (t) => ([[['z', 19, 7]], [['z', 19, 7], ['z', 21, 4]], [['z', 21, 4], ['Z', 20, 0]]] as Fx[])[phaseZ(t)],
  },
  sprout: {
    at: [4, 2],
    hourglass: (t) => [[sand(t), 19, 13]],
    sparkles: (t) => (phase3(t) ? [['spS', 1, 4], ['spB', 19, 0]] : [['spB', 0, 0], ['spS', 20, 6]]),
    zzz: (t) => ([[['z', 19, 16]], [['z', 19, 16], ['z', 20, 13]], [['z', 20, 13], ['Z', 20, 9]]] as Fx[])[phaseZ(t)],
  },
  other: {
    at: [4, 6],
    hourglass: (t) => [[sand(t), 18, 3]],
    sparkles: (t) => (phase3(t) ? [['spS', 2, 4], ['spB', 18, 6]] : [['spB', 1, 3], ['spS', 20, 9]]),
    zzz: (t) => ([[['z', 17, 8]], [['z', 17, 8], ['z', 19, 5]], [['z', 19, 5], ['Z', 19, 2]]] as Fx[])[phaseZ(t)],
  },
};

function frame(kind: CompanionKind, pose: Pose, t: number, stage: number, fx: Spot): Frame {
  if (kind === 'sprout') {
    if (pose === 'focus') return { map: flower(stage, Math.floor(t / 12) % 2, false), extra: FACE_FIX, fx: fx.hourglass(t) };
    if (pose === 'celebrate') return { map: flower(stage, Math.floor(t / 2) % 2, true), extra: FACE_FIX, fx: fx.sparkles(t) };
    if (pose === 'rest') return { map: flower(stage, 0, true), extra: FACE_FIX, fx: fx.zzz(t) };
    return { map: flower(stage, Math.floor(t / 6) % 2, blinking(t)), extra: FACE_FIX };
  }
  if (kind === 'blob') {
    if (pose === 'focus') return t % 16 < 14 ? { map: BLOB_SHUT, extra: SHINE, fx: fx.hourglass(t) } : { map: SQUASH_SHUT, extra: SHINE_SQUASH, fx: fx.hourglass(t) };
    if (pose === 'celebrate') return { map: BLOB_SHUT, extra: SHINE, dy: JUMP[t % 10], fx: fx.sparkles(t) };
    if (pose === 'rest') return { map: SQUASH_SHUT, extra: SHINE_SQUASH, fx: fx.zzz(t) };
    if (t % 8 >= 6) return { map: SQUASH, extra: SHINE_SQUASH };
    return { map: blinking(t) ? BLOB_SHUT : BLOB, extra: SHINE };
  }
  if (kind === 'owl') {
    if (pose === 'focus') return blinking(t) ? { map: OWL_SHUT, fx: fx.hourglass(t) } : { map: OWL_FOCUS, extra: OWL_FOCUS_LIGHT, fx: fx.hourglass(t) };
    if (pose === 'celebrate') return { map: OWL_HAPPY, extra: phase3(t) ? WINGS : [], dy: Math.min(0, Math.round(JUMP[t % 10] / 2)), fx: fx.sparkles(t) };
    if (pose === 'rest') return { map: OWL_SHUT, fx: fx.zzz(t) };
    return blinking(t) ? { map: OWL_SHUT } : { map: OWL, extra: OWL_LIGHT };
  }
  if (pose === 'focus') return { map: blinking(t) ? CAT_SHUT : CAT_FOCUS, extra: [...WHISK, ...TAIL_B], fx: fx.hourglass(t) };
  if (pose === 'celebrate') return { map: CAT_HAPPY, extra: [...WHISK, ...(Math.floor(t / 2) % 2 ? TAIL_A : TAIL_B)], dy: JUMP[t % 10], fx: fx.sparkles(t) };
  if (pose === 'rest') return { map: CAT_SHUT, extra: [...WHISK, ...TAIL_B], fx: fx.zzz(t) };
  return { map: blinking(t) ? CAT_SHUT : CAT, extra: [...WHISK, ...(Math.floor(t / 5) % 2 ? TAIL_A : TAIL_B)] };
}

/** The pixels of one frame: [x, y, color] on the grid, one per cell. `color` is Bit's (any CSS color). */
export function pixels(kind: CompanionKind, pose: Pose, t: number, opts: { stage?: number; color?: string } = {}): [number, number, string][] {
  const spot = kind === 'cat' || kind === 'sprout' ? SPOT[kind] : SPOT.other;
  const f = frame(kind, pose, t, opts.stage ?? 4, spot);
  const pal: Record<string, string> = { ...PAL[kind], ...(kind === 'blob' ? { C: opts.color ?? 'var(--accent)' } : {}) };
  const [ox, oy] = spot.at;
  const dy = f.dy ?? 0;
  // One color per cell: later layers (fixes, tail, effects) replace earlier ones.
  const grid = new Map<string, [number, number, string]>();
  const put = (x: number, y: number, c: string | undefined) => { if (c) grid.set(`${x},${y}`, [x, y, c]); };
  f.map.forEach((row, y) => { for (let x = 0; x < row.length; x++) if (row[x] !== '.') put(ox + x, oy + y + dy, pal[row[x]]); });
  for (const [x, y, ch] of f.extra ?? []) put(ox + x, oy + y + dy, pal[ch]);
  for (const [name, fx, fy] of f.fx ?? []) FX[name].forEach((row, y) => { for (let x = 0; x < row.length; x++) if (row[x] !== '.') put(fx + x, fy + y, PAL.fx[row[x]]); });
  return [...grid.values()];
}

/** One box-shadow per pixel, `s` CSS pixels each; the element sits one pixel up and left of the grid. */
export function shadow(px: [number, number, string][], s: number): string {
  return px.map(([x, y, c]) => `${(x + 1) * s}px ${(y + 1) * s}px 0 0 ${c}`).join(', ');
}

/** Sprout's stage from focus hours: seed, shoot (1 h), leaves (10 h), bud (25 h), bloom (50 h). */
export const sproutStage = (focusHours: number) => [1, 10, 25, 50].filter((h) => focusHours >= h).length;
