/** @type {import('next').NextConfig} */
const BACKEND = process.env.AIREPO_BACKEND_URL || 'http://127.0.0.1:18180';

const nextConfig = {
  reactStrictMode: true,
  output: 'export',
  // Note: Static export does not support rewrites.
  // The API prefix '/backend' will be handled natively by the Rust static file server.
};

module.exports = nextConfig;
