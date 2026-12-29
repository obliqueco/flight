type Space = "cockpit" | "interface";

const rooms = {
  cockpit: {
    speaker: [0.32, -0.16, -0.63],
    walls: [
      [-0.53, 0.53, 0.32, 4600],
      [-0.91, 0.41, 0.46, 7800],
      [-1.32, 0.48, 0.22, 3100],
    ],
  },
  interface: {
    speaker: [0.26, 0.02, -0.58],
    walls: [
      [-1.85, 1.85, 0.28, 3800],
      [-0.39, 1.45, 0.38, 5900],
      [-1.3, 2.4, 0.21, 2800],
    ],
  },
};

export function localPaths(space: Space, side: -1 | 1) {
  const { speaker, walls } = rooms[space];
  const origin = [side * speaker[0], speaker[1], speaker[2]];
  const direct = Math.hypot(...origin);
  function path(position: number[], reflection: number, cutoff: number) {
    const distance = Math.hypot(...position);
    return {
      position,
      delay: distance / 343,
      gain: (reflection * direct) / distance,
      cutoff,
    };
  }
  const early = [];
  const late = [];
  for (const [axis, wall] of walls.entries()) {
    const [, , reflect, cutoff] = wall;
    for (const face of [0, 1]) {
      const image = origin.slice();
      image[axis] = 2 * wall[face] - origin[axis];
      early.push(path(image, reflect, cutoff));
      const second = image.slice();
      second[axis] = 2 * wall[1 - face] - image[axis];
      late.push(path(second, reflect * reflect, cutoff * 0.8));
    }
  }
  const strongest = (a: { gain: number }, b: { gain: number }) =>
    b.gain - a.gain;
  return [
    path(origin, 1, 19000),
    ...early.sort(strongest).slice(0, 2),
    late.sort(strongest)[0],
  ];
}

export function listeningSpace(
  ctx: AudioContext,
  output: AudioNode,
  space: Space,
) {
  const speakers = new GainNode(ctx, {
    channelCount: 2,
    channelCountMode: "explicit",
    gain: 0.58,
  });
  const split = new ChannelSplitterNode(ctx, { numberOfOutputs: 2 });
  speakers.connect(split);
  for (const side of [-1, 1] as const) {
    for (const { position, delay, gain, cutoff } of localPaths(space, side)) {
      const [positionX, positionY, positionZ] = position;
      const tap = new DelayNode(ctx, { maxDelayTime: 0.05, delayTime: delay });
      split.connect(tap, side < 0 ? 0 : 1);
      tap
        .connect(
          new BiquadFilterNode(ctx, {
            type: "lowpass",
            frequency: Math.min(cutoff, ctx.sampleRate * 0.48),
            Q: -3,
          }),
        )
        .connect(
          new PannerNode(ctx, {
            panningModel: "HRTF",
            positionX,
            positionY,
            positionZ,
            rolloffFactor: 0,
          }),
        )
        .connect(new GainNode(ctx, { gain }))
        .connect(output);
    }
  }
  return speakers;
}
