import { describe, expect, it } from "vitest";
import { COMMANDS, matchCommand } from "./commands";

describe("typed commands", () => {
  it("matches a sentence to the nearest command and names it", () => {
    expect(matchCommand("please stay a bit closer")).toEqual({ name: "closer", label: "stay closer" });
    expect(matchCommand("Give me some space")?.label).toBe("stay back");
    expect(matchCommand("hold on, stay here")?.name).toBe("wait");
    expect(matchCommand("keep to my left")?.name).toBe("left");
    expect(matchCommand("RIGHT side please")?.name).toBe("right");
    expect(matchCommand("ok follow me again")?.name).toBe("follow");
  });

  it("finds nothing in a sentence that is not a command", () => {
    expect(matchCommand("sing")).toBeNull();
    expect(matchCommand("   ")).toBeNull();
  });

  it("lists six commands to offer instead", () => {
    expect(COMMANDS.map((c) => c.label)).toEqual(["follow me", "wait", "stay closer", "stay back", "keep left", "keep right"]);
  });
});
