from web3 import Web3
import math
w3 = Web3(Web3.HTTPProvider("https://mainnet.base.org"))
USDC = w3.to_checksum_address("0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913")
WETH = w3.to_checksum_address("0x4200000000000000000000000000000000000006")
CBBTC = w3.to_checksum_address("0xcbB7C0000aB88B473b1f5aFd9ef808440eed33Bf")
AERO = w3.to_checksum_address("0x940181a94A35A4569E4529A3CDfB74e38FD98631")
DEC = {USDC: 6, WETH: 18, CBBTC: 8, AERO: 18}
SYM = {USDC: "USDC", WETH: "WETH", CBBTC: "cbBTC", AERO: "AERO"}
v3_abi = [{"inputs":[],"name":"slot0","outputs":[{"type":"uint160"},{"type":"int24"},{"type":"uint16"},{"type":"uint16"},{"type":"uint16"},{"type":"uint32"},{"type":"bool"}],"stateMutability":"view","type":"function"},{"inputs":[],"name":"token0","outputs":[{"type":"address"}],"stateMutability":"view","type":"function"},{"inputs":[],"name":"token1","outputs":[{"type":"address"}],"stateMutability":"view","type":"function"}]
sl_abi = [{"inputs":[],"name":"slot0","outputs":[{"type":"uint160"},{"type":"int24"},{"type":"uint16"},{"type":"uint16"},{"type":"uint16"},{"type":"bool"}],"stateMutability":"view","type":"function"},{"inputs":[],"name":"token0","outputs":[{"type":"address"}],"stateMutability":"view","type":"function"},{"inputs":[],"name":"token1","outputs":[{"type":"address"}],"stateMutability":"view","type":"function"}]
a2_abi = [{"inputs":[],"name":"getReserves","outputs":[{"type":"uint256"},{"type":"uint256"},{"type":"uint256"}],"stateMutability":"view","type":"function"},{"inputs":[],"name":"token0","outputs":[{"type":"address"}],"stateMutability":"view","type":"function"},{"inputs":[],"name":"token1","outputs":[{"type":"address"}],"stateMutability":"view","type":"function"}]
edges = []
def add_v3(name, addr, abi, fee):
    c = w3.eth.contract(address=w3.to_checksum_address(addr), abi=abi)
    t0, t1 = c.functions.token0().call(), c.functions.token1().call()
    sq = c.functions.slot0().call()[0]
    p01 = ((sq / (2**96)) ** 2) * (10 ** (DEC[t0] - DEC[t1]))
    edges.append((t0, t1, (1 - fee) * p01, f"{name}:{SYM[t0]}->{SYM[t1]}"))
    edges.append((t1, t0, (1 - fee) / p01, f"{name}:{SYM[t1]}->{SYM[t0]}"))
def add_a2(name, addr, fee):
    c = w3.eth.contract(address=w3.to_checksum_address(addr), abi=a2_abi)
    t0, t1 = c.functions.token0().call(), c.functions.token1().call()
    r = c.functions.getReserves().call()
    r0, r1 = r[0] / (10 ** DEC[t0]), r[1] / (10 ** DEC[t1])
    p01 = r1 / r0
    edges.append((t0, t1, (1 - fee) * p01, f"{name}:{SYM[t0]}->{SYM[t1]}"))
    edges.append((t1, t0, (1 - fee) / p01, f"{name}:{SYM[t1]}->{SYM[t0]}"))
add_v3("UniV3", "0xd0b53D9277642d899DF5C87A3966A349A798F224", v3_abi, 0.0005)
add_v3("CakeV3", "0x72ab388e2e2f6facef59e3c3fa2c4e29011c2d38", v3_abi, 0.0001)
add_v3("AeroCL", "0xb2cc224c1c9feE385f8ad6a55b4d94E92359DC59", sl_abi, 0.0005)
add_a2("AeroV2", "0xcDAC0d6c6C59727a65F871236188350531885C43", 0.0030)
add_v3("UniV3", "0xfBB6Eed8e7aa03B138556eeDaF5D271A5e1e43ef", v3_abi, 0.0005)
add_v3("UniV3", "0x8c7080564b5a792a33ef2fd473fba6364d5495e5", v3_abi, 0.0005)
add_a2("AeroV2", "0x6cDcb1C4A4D1C3C6d054B27Ac5B77e89eAFb971d", 0.0030)
add_a2("AeroV2", "0x7f670f78B17dEC44d5Ef68a48740b6f8849cc2e6", 0.0030)
best2 = (-999.0, "")
best3 = (-999.0, "")
for u1, v1, r1, n1 in edges:
    if u1 != USDC: continue
    for u2, v2, r2, n2 in edges:
        if u2 != v1: continue
        if v2 == USDC:
            net = (r1 * r2 - 1.0) * 100
            if net > best2[0]: best2 = (net, f"{n1} -> {n2}")
        for u3, v3, r3, n3 in edges:
            if u3 == v2 and v3 == USDC and v2 != USDC:
                net = (r1 * r2 * r3 - 1.0) * 100
                if net > best3[0]: best3 = (net, f"{n1} -> {n2} -> {n3}")
print("--- STAGE 2 SPIDERWEB: 8 LIVE BASE POOLS ---")
print(f"Best 2-Hop After Fees: {best2[0]:+.4f}% | {best2[1]}")
print(f"Best 3-Hop Triangle  : {best3[0]:+.4f}% | {best3[1]}")
print(f"Triangle -log Score  : {-math.log(1 + best3[0]/100):+.6f} (Below 0 = PROFIT!)")
