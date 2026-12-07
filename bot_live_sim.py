from web3 import Web3
import math
w3 = Web3(Web3.HTTPProvider("http://127.0.0.1:8545"))
ACCT = w3.to_checksum_address("0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266")
PK = "0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80"
HANDS = w3.to_checksum_address("0x7Ea599b0145d09A758F8C793ae2a3E2457E58011")
USDC = w3.to_checksum_address("0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913")
WETH = w3.to_checksum_address("0x4200000000000000000000000000000000000006")
UNI_V3 = w3.to_checksum_address("0xd0b53D9277642d899DF5C87A3966A349A798F224")
AERO_V2 = w3.to_checksum_address("0xcDAC0d6c6C59727a65F871236188350531885C43")
DEAD = w3.to_checksum_address("0x000000000000000000000000000000000000dEaD")
u3 = w3.eth.contract(address=UNI_V3, abi=[{"inputs":[],"name":"slot0","outputs":[{"type":"uint160"},{"type":"int24"},{"type":"uint16"},{"type":"uint16"},{"type":"uint16"},{"type":"uint32"},{"type":"bool"}],"stateMutability":"view","type":"function"}])
a2 = w3.eth.contract(address=AERO_V2, abi=[{"inputs":[],"name":"getReserves","outputs":[{"type":"uint256"},{"type":"uint256"},{"type":"uint256"}],"stateMutability":"view","type":"function"},{"inputs":[{"type":"uint256"},{"type":"address"}],"name":"getAmountOut","outputs":[{"type":"uint256"}],"stateMutability":"view","type":"function"},{"inputs":[{"type":"uint256"},{"type":"uint256"},{"type":"address"},{"type":"bytes"}],"name":"swap","outputs":[],"stateMutability":"nonpayable","type":"function"}])
weth = w3.eth.contract(address=WETH, abi=[{"inputs":[],"name":"deposit","outputs":[],"stateMutability":"payable","type":"function"},{"inputs":[{"type":"address"},{"type":"uint256"}],"name":"transfer","outputs":[{"type":"bool"}],"stateMutability":"nonpayable","type":"function"}])
usdc = w3.eth.contract(address=USDC, abi=[{"inputs":[{"type":"address"}],"name":"balanceOf","outputs":[{"type":"uint256"}],"stateMutability":"view","type":"function"}])
hands = w3.eth.contract(address=HANDS, abi=[{"inputs":[{"type":"address"},{"type":"uint256"},{"type":"uint256"},{"components":[{"type":"uint8"},{"type":"address"},{"type":"address"},{"type":"bool"}],"type":"tuple[]"}],"name":"executeArb","outputs":[],"stateMutability":"nonpayable","type":"function"}])
def send(fn, val=0, gas=1500000):
    tx = fn.build_transaction({"from": ACCT, "value": val, "gas": gas, "nonce": w3.eth.get_transaction_count(ACCT), "gasPrice": w3.eth.gas_price})
    stx = w3.eth.account.sign_transaction(tx, PK)
    return w3.eth.wait_for_transaction_receipt(w3.eth.send_raw_transaction(stx.raw_transaction))
def brain_scan():
    sq = u3.functions.slot0().call()[0]
    px_u3 = ((sq / (2**96)) ** 2) * 1e12
    r = a2.functions.getReserves().call()
    r_eth, r_usdc = r[0] / 1e18, r[1] / 1e6
    px_a2 = r_usdc / r_eth
    M = px_u3 * 0.9995 * r_eth * 0.997
    loan = max(0.0, (math.sqrt(M * r_usdc) - r_usdc) / 0.997)
    return px_u3, px_a2, loan
print("--- STAGE 5.1: NERVOUS SYSTEM ONLINE ---")
p1, p2, loan = brain_scan()
if loan < 500:
    print(f"[SCAN 1 - CALM] UniV3: ${p1:,.2f} | AeroV2: ${p2:,.2f} -> WAIT")
    print("[EVENT] Simulating Whale dumping 80 WETH into AeroV2...")
    send(weth.functions.deposit(), val=80*10**18, gas=100000)
    send(weth.functions.transfer(AERO_V2, 80*10**18), gas=100000)
    out = a2.functions.getAmountOut(80*10**18, WETH).call()
    send(a2.functions.swap(0, out, DEAD, b""), gas=200000)
    p1, p2, loan = brain_scan()
print(f"[SCAN 2 - BREAK!] UniV3: ${p1:,.2f} | AeroV2: ${p2:,.2f} | Calculus Optimal Loan: ${loan:,.2f}")
steps = [(1, AERO_V2, USDC, False), (0, UNI_V3, WETH, True)]
loan_raw = int(loan * 1e6)
hands.functions.executeArb(USDC, loan_raw, 100*10**6, steps).call({"from": ACCT, "gas": 1500000})
print("[SAFETY CHECK] eth_call PASSED with 1.5M gas! Firing WhaleHands...")
bal_before = usdc.functions.balanceOf(ACCT).call() / 1e6
rc = send(hands.functions.executeArb(USDC, loan_raw, 100*10**6, steps), gas=1500000)
bal_after = usdc.functions.balanceOf(ACCT).call() / 1e6
print(f"[RECEIPT] Status: {rc.status} (1=OK) | Gas Used: {rc.gasUsed:,}")
print(f"[WALLET] USDC Before: ${bal_before:,.2f} -> After: ${bal_after:,.2f}")
print(f"[PROFIT LANDED!] +${bal_after - bal_before:,.2f} USDC in 1 automatic transaction!")
