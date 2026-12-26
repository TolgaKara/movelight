const drawings = import.meta.glob<string>("./pieces/*.svg", {
  eager: true,
  import: "default",
  query: "?url",
});

/** The address of the drawing for a piece such as `wN`. */
export function drawingOf(piece: string): string | undefined {
  return drawings[`./pieces/${piece}.svg`];
}
