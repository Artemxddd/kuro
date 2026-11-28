import type { View } from "./view";
import { viewKey } from "./view";

/** Навигация по разделам с историей «назад / вперёд» */
class Nav {
  view = $state<View>({ kind: "library" });
  private back: View[] = $state([]);
  private fwd: View[] = $state([]);
  /** Направление перехода: 1 — вперёд, −1 — назад (для анимации экранов) */
  direction = $state<1 | -1>(1);

  canBack = $derived(this.back.length > 0);
  canForward = $derived(this.fwd.length > 0);

  go(v: View) {
    if (viewKey(v) === viewKey(this.view)) {
      this.view = v; // тот же раздел: просто обновляем параметры (например, текст поиска)
      return;
    }
    this.back = [...this.back.slice(-40), this.view];
    this.fwd = [];
    this.direction = 1;
    this.view = v;
  }

  goBack() {
    const prev = this.back.at(-1);
    if (!prev) return;
    this.back = this.back.slice(0, -1);
    this.fwd = [this.view, ...this.fwd];
    this.direction = -1;
    this.view = prev;
  }

  goForward() {
    const next = this.fwd[0];
    if (!next) return;
    this.fwd = this.fwd.slice(1);
    this.back = [...this.back, this.view];
    this.direction = 1;
    this.view = next;
  }

  /** Открыть карточку исполнителя. В строке может быть несколько имён через запятую: берём первое */
  artist(name: string, id?: string) {
    const first = name.split(/,\s*| feat\. | & /i)[0]?.trim() || name;
    this.go({ kind: "artist", name: first, id });
  }

  album(id: string) {
    this.go({ kind: "album", id });
  }

  search(query: string) {
    this.go({ kind: "search", query });
  }
}

export const nav = new Nav();
