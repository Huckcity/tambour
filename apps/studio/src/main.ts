// Walking skeleton entrypoint for Tambour Studio (replaced by Wave 2 Streams F & G).
const app = document.getElementById('app');
if (app) {
  app.innerHTML = `
    <main style="font-family: 'Plus Jakarta Sans', system-ui, sans-serif; padding: 24px; background: #1B1E23; color: #F5F0E6; min-height: 100vh;">
      <h1 style="font-family: 'Fraunces', Georgia, serif; margin: 0 0 8px;">Tambour Studio</h1>
      <p style="color: #B4AEA2; margin: 0;">Walking skeleton active — ready for Wave 2 studio &amp; 3D thread renderer.</p>
      <canvas id="tambour-canvas" width="720" height="540" style="margin-top: 16px; border: 1px dashed #A66E22; background: #EFE7D6;"></canvas>
    </main>
  `;
}
