<script lang="ts">
  const radiusX = 52;
  const radiusY = 21;
  const depth = 13;
  const coins = [
    { x: 69, y: 67 },
    { x: 66, y: 54 },
    { x: 72, y: 41 },
  ];
  const ridgeAngles = Array.from({ length: 18 }, (_, index) => 0.16 + index * 0.17);
</script>

<svg width="34" height="27" viewBox="0 0 139 112" aria-hidden="true">
  {#each coins as { x, y }, index (y)}
    <path
      d="M {x - radiusX} {y} v {depth} a {radiusX} {radiusY} 0 0 0 {2 *
        radiusX} 0 v {-depth} a {radiusX} {radiusY} 0 0 1 {-2 * radiusX} 0 Z"
    />
    {#each ridgeAngles as angle (angle)}
      <path
        class="ridge"
        d="M {x + radiusX * Math.cos(angle)} {y + radiusY * Math.sin(angle)} v {depth}"
      />
    {/each}
    <ellipse cx={x} cy={y} rx={radiusX} ry={radiusY} />
    {#if index === coins.length - 1}
      <path class="texture" d="M 50 46 l 13 -9 M 66 46 l 13 -9 M 82 46 l 13 -9" />
    {/if}
  {/each}
</svg>

<style>
  svg {
    flex-shrink: 0;
    fill: var(--coin-fill);
    stroke: var(--accent);
    stroke-width: 1.8;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
  .ridge {
    stroke-width: 0.7;
    opacity: 0.6;
  }
  .texture {
    stroke-width: 0.9;
    opacity: 0.4;
  }
</style>
