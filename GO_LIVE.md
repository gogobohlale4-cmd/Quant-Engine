# Quant-Engine US East VPS Go-Live Guide

1. Rent a US East Ubuntu 22.04 VPS + fund a fresh Base wallet with ~R100-R400 ETH.
2. Clone & build:
   git clone https://github.com/gogobohlale4-cmd/Quant-Engine.git && cd Quant-Engine
   cd hands && forge build && cd ../rust_brain && cargo build --release && cd ..
3. Deploy WhaleHands.sol once:
   export PRIVATE_KEY="YOUR_KEY" RPC_URL="YOUR_BASE_RPC"
   python3 deploy_live.py
4. Run 24/7 with live execution:
   export $(cat .env | xargs) PRIVATE_KEY="YOUR_KEY" WS_URL="YOUR_BASE_WSS" FOREVER=1 LIVE_EXEC=1
   ./rust_brain/target/release/rust_brain
