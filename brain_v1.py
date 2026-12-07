from web3 import Web3
import math
w3 = Web3(Web3.HTTPProvider("https://mainnet.base.org"))
WETH = w3.to_checksum_address("0x4200000000000000000000000000000000000006")
v3_abi = [{"inputs":[],"name":"slot0","outputs":[{"type":"uint160"},{"type":"int24"},{"type":"uint16"},{"type":"uint16"},{"type":"uint16"},{"type":"uint32"},{"type":"bool"}],"stateMutability":"view","type":"function"},{"inputs":[],"name":"token0","outputs":[{"type":"address"}],"stateMutability":"view","type":"function"}]
sl_abi = [{"inputs":[],"name":"slot0","outputs":[{"type":"uint160"},{"type":"int24"},{"type":"uint16"},{"type":"uint16"},{"type":"uint16"},{"type":"bool"}],"stateMutability":"view","type":"function"},{"inputs":[],"name":"token0","outputs":[{"type":"address"}],"stateMutability":"view","type":"function"}]
a2_abi = [{"inputs":[],"name":"getReserves","outputs":[{"type":"uint256"},{"type":"uint256"},{"type":"uint256"}],"stateMutability":"view","type":"function"},{"inputs":[],"name":"token0","outputs":[{"type":"address"}],"stateMutability":"view","type":"function"}]
u3 = w3.eth.contract(address=w3.to_checksum_address("0xd0b53D9277642d899DF5C87A3966A349A798F224"), abi=v3_abi)
p3 = w3.eth.contract(address=w3.to_checksum_address("0x72ab388e2e2f6facef59e3c3fa2c4e29011c2d38"), abi=v3_abi)
sl = w3.eth.contract(address=w3.to_checksum_address("0xb2cc224c1c9feE385f8ad6a55b4d94E92359DC59"), abi=sl_abi)
a2 = w3.eth.contract(address=w3.to_checksum_address("0xcDAC0d6c6C59727a65F871236188350531885C43"), abi=a2_abi)
u3_r = (u3.functions.slot0().call()[0] / (2**96)) ** 2
u3_px = (u3_r * 1e12) if u3.functions.token0().call() == WETH else (1e12 / u3_r)
p3_r = (p3.functions.slot0().call()[0] / (2**96)) ** 2
p3_px = (p3_r * 1e12) if p3.functions.token0().call() == WETH else (1e12 / p3_r)
sl_r = (sl.functions.slot0().call()[0] / (2**96)) ** 2
sl_px = (sl_r * 1e12) if sl.functions.token0().call() == WETH else (1e12 / sl_r)
res = a2.functions.getReserves().call()
a2_t0 = a2.functions.token0().call()
r_eth = (res[0] / 1e18) if a2_t0 == WETH else (res[1] / 1e18)
r_usdc = (res[1] / 1e6) if a2_t0 == WETH else (res[0] / 1e6)
a2_px = r_usdc / r_eth
shops = [("UniV3 0.05%", u3_px, 0.0005), ("CakeV3 0.01%", p3_px, 0.0001), ("AeroCL 0.05%", sl_px, 0.0005), ("AeroV2 0.30%", a2_px, 0.0030)]
buy = min(shops, key=lambda s: s[1])
sell = max(shops, key=lambda s: s[1])
raw_gap = ((sell[1] - buy[1]) / buy[1]) * 100
fees = (buy[2] + sell[2]) * 100
net_pct = raw_gap - fees
k_eff = (1 - buy[2]) * 0.997 / buy[1]
opt_loan = max(0.0, (math.sqrt(r_usdc * r_eth * k_eff) - r_eth) / k_eff)
sig = "FIRE!" if net_pct > 0.01 else "HOLD - Fees > Gap"
print("--- STAGE 2 BRAIN: 4 BASE SHOPS + FEES + CALCULUS ---")
print(f"Buy Best : {buy[0]} @ ${buy[1]:,.2f} (fee {buy[2]*100:.2f}%)")
print(f"Sell Best: {sell[0]} @ ${sell[1]:,.2f} (fee {sell[2]*100:.2f}%)")
print(f"AeroCL   : ${sl_px:,.2f} | UniV3: ${u3_px:,.2f}")
print(f"Raw Gap: {raw_gap:.4f}% | Total Fees: {fees:.4f}% | Net Edge: {net_pct:.4f}%")
print(f"Balancer 0% Flash Loan Signal: {sig}")
print(f"Calculus Optimal Loan (vs AeroV2): ${opt_loan:,.2f}")
