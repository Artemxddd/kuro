<script lang="ts">
  import { yandex, spotify } from "../lib/providers/registry";
  import { nav } from "../lib/nav.svelte";

  /** Подключённые сервисы: значки в углу окна ведут на страницу «Сервисы» */
  let services = $derived(
    [
      yandex.account ? { id: "yandex", mark: "Я", name: "Яндекс Музыка", cls: "ya" } : null,
      spotify.account ? { id: "spotify", mark: "S", name: "Spotify", cls: "sp" } : null,
    ].filter((x) => x !== null),
  );
</script>

<div class="services">
  {#each services as s (s.id)}
    <button class="mark {s.cls}" title="{s.name} — подключено" onclick={() => nav.go({ kind: "services" })}>
      {s.mark}
    </button>
  {/each}
  <button class="mark add" title="Сервисы и вход в аккаунты" onclick={() => nav.go({ kind: "services" })}>
    +
  </button>
</div>

<style>
  .services {
    display: flex;
    align-items: center;
    gap: 6px;
    padding-right: 10px;
  }
  .mark {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    font-size: 11px;
    font-weight: 700;
    color: #fff;
    border: 1px solid var(--line);
    background: var(--panel-2);
    transition: transform 0.12s;
  }
  .mark:hover {
    transform: scale(1.08);
  }
  .mark.ya {
    background: #fc3f1d;
    border-color: transparent;
  }
  .mark.sp {
    background: #1db954;
    border-color: transparent;
  }
  .mark.add {
    color: var(--muted);
    font-size: 14px;
    font-weight: 400;
  }
</style>
