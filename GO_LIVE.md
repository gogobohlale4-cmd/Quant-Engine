# Quant-Engine US East VPS Go-Live Guide

1. Spin up Oracle Cloud Always Free (Ashburn) or Hetzner Ashburn VPS (Ubuntu 22.04).
2. Clone & build:
   git clone https://github.com/gogobohlale4-cmd/Quant-Engine.git && cd Quant-Engine
   cd hands && forge build && cd ../rust_brain && cargo build --release && cd ..
3. Deploy WhaleHands.sol once with Base ETH wallet:
   export PRIVATE_KEY="YOUR_KEY" RPC_URL="YOUR_ALCHEMY_HTTPS"
   python3 deploy_live.py
4. Run 24/7 in tmux (BLOCK_SKIP=3 for ~8 days on Free Alchemy; set BLOCK_SKIP=1 after paid RPC):
   export $(cat .env | xargs) PRIVATE_KEY="YOUR_KEY" WS_URL="YOUR_ALCHEMY_WSS" BLOCK_SKIP=3 FOREVER=1 LIVE_EXEC=1
   ./rust_brain/target/release/rust_brain
