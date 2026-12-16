# Cinema Projector

The projector combines the web interface and backend API in one image. In production,
the backend serves the frontend build from `dist`.

## Development

* Backend: `cd backend && cargo run -- -m /data/cinema-files/processed/`
* Frontend: `cd frontend && npm install && npm run serve`
