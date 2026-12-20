<script lang="ts">
  import type { Device } from '../types'
  import { artworkFor } from '../model.svelte'
  let {
    device,
    small = false,
    large = false,
  }: { device: Device; small?: boolean; large?: boolean } = $props()
</script>

<div
  class={[
    'device-art',
    {
      small,
      large,
      laptop: device.kind === 'wmi' || device.connector === 'Internal',
      inactive: device.brightness === null,
    },
  ]}
  aria-hidden="true"
>
  <div class="stand"></div>
  <div class="bezel">
    <div class="glass" style:background-image={`url("/art/screens/${artworkFor(device)}.webp")`}></div>
  </div>
  <div class="base"></div>
</div>

<style>
  .device-art {
    width: 84px;
    aspect-ratio: 1.36;
    position: relative;
    isolation: isolate;
    flex: none;
  }
  .small {
    width: 46px;
  }
  .large {
    width: 113px;
  }
  .stand {
    background: linear-gradient(#575756, #b5b6b8 60%, #d0d2d4);
    position: absolute;
    bottom: 5%;
    left: 42%;
    width: 16%;
    height: 22%;
    clip-path: polygon(8% 0%, 92% 0%, 100% 100%, 0% 100%);
  }
  .base {
    position: absolute;
    width: 40%;
    height: 4%;
    left: 30%;
    bottom: 2%;
    border-radius: 22%/46%;
    background: linear-gradient(175deg, #e6e5e4, #9d9fa1 80%);
    box-shadow: 0 1px 2px #181e2b36;
  }
  .bezel {
    position: absolute;
    inset: 0% 0% 19%;
    border-radius: 5%/8%;
    background: linear-gradient(128deg, #45454a, #14141a 70%, #474649);
    box-shadow:
      0 1px 2px #1c1c2729,
      inset 0 0 0 0.7px #1c1c2480;
  }
  .glass {
    position: absolute;
    inset: 5% 3% 7%;
    border-radius: 2.5%/4%;
    background: #304657 center / cover;
  }
  .laptop .stand {
    display: none;
  }
  .laptop .bezel {
    inset: 8% 7% 10%;
    border-radius: 6% 6% 1% 1%/9% 9% 2% 2%;
  }
  .laptop .glass {
    inset: 6% 3.7% 6%;
  }
  .laptop .base {
    left: 0;
    width: 100%;
    height: 6%;
    border-radius: 1px 1px 7% 7%/1px 1px 95% 95%;
    bottom: 5%;
    background: linear-gradient(#e5e6e7 10%, #acaeb4 70%, #818288);
  }
  .laptop .base::after {
    content: '';
    position: absolute;
    width: 17%;
    left: 41.5%;
    height: 45%;
    top: 0;
    background: #77777b;
    border-radius: 0 0 8px 8px;
  }
  .inactive {
    filter: grayscale(1);
    opacity: 0.7;
  }
</style>
