// The commands of decker Stage that draw paths on the canvas and edit their points. Each
// puts a tool in hand (PathLayer.svelte), which does the work and puts itself down.

import type { Command, CommandId } from "$ui/commands/registry";
import type { OpenPresentation } from "$ui/slides/open.svelte";
import { chosenElements } from "$ui/slides/selection";
import type { PathTool } from "$ui/slides/source";

/** What these commands need from the window. */
export interface PathWindow {
  /** The tool of paths in hand; `null` for none. */
  pathTool: PathTool | null;
}

/** The commands of paths: two of the Insert menu, one of the Arrange menu. */
export function pathCommands(presentation: OpenPresentation, window: PathWindow): Command[] {
  /** Whether the canvas shows something to draw on. */
  const onCanvas = (): boolean => presentation.slide !== null || presentation.design !== null;
  /** Whether what is selected is one path of the slide itself: in a group it has no points of its own. */
  const onPath = (): boolean => {
    const [id, ...others] = chosenElements(presentation.selection);
    if (id === undefined || others.length > 0) return false;
    const kind = presentation.element(id)?.kind;
    const free = presentation.frames.some((frame) => frame.element === id && frame.group === null);
    return free && kind?.type === "Shape" && kind.value.kind === "Path";
  };
  /** Puts a tool in hand, or down when it is there. Paths are drawn with everything on the slide. */
  const take = (id: CommandId, tool: PathTool, enabled: () => boolean): Command => ({
    id,
    enabled,
    active: () => window.pathTool === tool,
    run: () => {
      presentation.viewClick(null);
      window.pathTool = window.pathTool === tool ? null : tool;
    },
  });
  return [take("insertFreehand", "freehand", onCanvas), take("insertPath", "points", onCanvas), take("editPoints", "edit", onPath)];
}
