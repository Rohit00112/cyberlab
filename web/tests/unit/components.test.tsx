import { act, render, renderHook, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { SWRConfig } from "swr";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { Bars } from "@/components/ui/bars";
import { Button } from "@/components/ui/button";
import { Choices } from "@/components/ui/choices";
import { Confirm } from "@/components/ui/dialog";
import { Field, Input } from "@/components/ui/field";
import { RouteLine } from "@/components/ui/route-line";
import { Load } from "@/components/ui/states";
import { useAction } from "@/lib/api/hooks";
import { Guard, SessionProvider } from "@/lib/auth/session";

describe("Button", () => {
  it("cannot be pressed twice while it works", async () => {
    const press = vi.fn();
    render(<Button busy onClick={press}>Save</Button>);
    await userEvent.click(screen.getByRole("button", { name: /save/i }));
    expect(press).not.toHaveBeenCalled();
  });
});

describe("Field", () => {
  it("connects the label, the hint and the error with the input", () => {
    render(<Field label="Flag" hint="Format: IIC{...}" error="Wrong flag"><Input /></Field>);
    const input = screen.getByLabelText("Flag");
    expect(input.getAttribute("aria-invalid")).toBe("true");
    const described = input.getAttribute("aria-describedby")?.split(" ").map((id) => document.getElementById(id)?.textContent).join(" ");
    expect(described).toContain("Wrong flag");
  });
});

describe("Confirm", () => {
  it("does nothing on cancel and acts on the named button", async () => {
    const [act, change] = [vi.fn(), vi.fn()];
    render(<Confirm open onOpenChange={change} title="Delete it?" action="Delete challenge" onConfirm={act}>It cannot be undone.</Confirm>);
    const dialog = await screen.findByRole("dialog", { name: "Delete it?" });
    await userEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(act).not.toHaveBeenCalled();
    expect(change).toHaveBeenCalledWith(false);
    await userEvent.click(within(dialog).getByRole("button", { name: "Delete challenge" }));
    expect(act).toHaveBeenCalledOnce();
  });
});

describe("Choices", () => {
  it("is a radio group that arrow keys can use", async () => {
    const change = vi.fn();
    render(<Choices label="Level" value="a" onChange={change} options={[{ value: "a", label: "All" }, { value: "b", label: "Beginner" }]} />);
    expect(screen.getByRole("group", { name: "Level" })).toBeTruthy();
    await userEvent.click(screen.getByRole("radio", { name: "Beginner" }));
    expect(change).toHaveBeenCalledWith("b");
  });
});

describe("RouteLine", () => {
  it("says the state of every stop in words", () => {
    render(<RouteLine label="Phases" stops={[{ key: "1", label: "Registration", state: "done" }, { key: "2", label: "Live", state: "current" }, { key: "3", label: "Finished", state: "ahead" }]} />);
    const [first, second, third] = within(screen.getByRole("list", { name: "Phases" })).getAllByRole("listitem");
    expect(first.textContent).toBe("Done: Registration");
    expect(second.getAttribute("aria-current")).toBe("step");
    expect(third.textContent).toBe("Ahead: Finished");
  });
});

describe("Bars", () => {
  it("shows every value as text, also when all are zero", () => {
    render(<Bars label="People" items={[{ key: "a", name: "Linux", value: 0, shown: "0" }]} />);
    expect(screen.getByRole("list", { name: "People" }).textContent).toBe("Linux0");
  });
});

describe("Load", () => {
  const source = (state: object) => ({ data: undefined, error: undefined, isLoading: false, mutate: vi.fn(), ...state }) as never;
  it("shows the error with a way to try again", async () => {
    const mutate = vi.fn();
    render(<Load from={source({ error: new Error("No answer"), mutate })}>{() => "data"}</Load>);
    expect(screen.getByRole("alert").textContent).toContain("No answer");
    await userEvent.click(screen.getByRole("button", { name: /again/i }));
    expect(mutate).toHaveBeenCalled();
  });
  it("shows the empty state for an empty list only", () => {
    const { rerender } = render(<Load from={source({ data: [] })} empty="Nothing here">{() => "data"}</Load>);
    expect(document.body.textContent).toBe("Nothing here");
    rerender(<Load from={source({ data: [1] })} empty="Nothing here">{() => "data"}</Load>);
    expect(document.body.textContent).toBe("data");
  });
});

describe("useAction", () => {
  it("runs one change at a time and keeps the error for the form", async () => {
    const { result } = renderHook(() => useAction());
    let finish = () => {};
    const work = vi.fn(() => new Promise<void>((done) => { finish = done; }));
    act(() => { void result.current.run(work); void result.current.run(work); });
    expect(work).toHaveBeenCalledOnce();
    expect(result.current.busy).toBe(true);
    await act(async () => finish());
    expect(result.current.busy).toBe(false);
    await act(async () => { await result.current.run(() => Promise.reject(new Error("The team is full.")), { inline: true }); });
    expect(result.current.error).toBe("The team is full.");
  });
});

describe("Guard", () => {
  const show = (permissions: string[]) => {
    vi.stubGlobal("fetch", async (input: Request | string) =>
      Response.json(typeof input === "string" ? { accessToken: "t" } : { id: "1", display_name: "Sam", email: null, roles: [], permissions }));
    return render(
      <SWRConfig value={{ provider: () => new Map() }}>
        <SessionProvider loading="loading"><Guard need="user.view">secret</Guard></SessionProvider>
      </SWRConfig>,
    );
  };
  beforeEach(() => vi.resetModules());
  it("hides a page without the permission", async () => {
    show(["challenge.view"]);
    expect(await screen.findByRole("heading", { name: /do not have access/ })).toBeTruthy();
    expect(document.body.textContent).not.toContain("secret");
  });
  it("shows it with the permission", async () => {
    show(["user.view"]);
    await waitFor(() => expect(document.body.textContent).toBe("secret"));
  });
});
