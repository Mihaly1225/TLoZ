const http = require('node:http');
const fs = require('node:fs/promises');
const path = require('node:path');

const files = new Map([
  ['/', ['index.html', 'text/html; charset=utf-8']],
  ['/style.css', ['style.css', 'text/css; charset=utf-8']],
  ['/game.js', ['game.js', 'text/javascript; charset=utf-8']],
  ['/world.mjs', ['world.mjs', 'text/javascript; charset=utf-8']],
  ['/art.mjs', ['art.mjs', 'text/javascript; charset=utf-8']],
  ['/combat.mjs', ['combat.mjs', 'text/javascript; charset=utf-8']],
]);

const server = http.createServer(async (request, response) => {
  const entry = files.get(new URL(request.url, 'http://localhost').pathname);
  if (!entry) {
    response.writeHead(404).end();
    return;
  }
  try {
    const content = await fs.readFile(path.join(__dirname, entry[0]));
    response.writeHead(200, {'Content-Type': entry[1]}).end(content);
  } catch {
    response.writeHead(500).end();
  }
});

server.listen(Number(process.env.PORT ?? 3000), '0.0.0.0');
