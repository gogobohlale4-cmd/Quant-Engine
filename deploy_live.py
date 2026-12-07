import json, os, sys
from web3 import Web3
rpc = os.getenv("RPC_URL", "https://mainnet.base.org")
w3 = Web3(Web3.HTTPProvider(rpc))
assert w3.is_connected(), "RPC connection failed"
print(f"[CONNECTED] {rpc} | Block #{w3.eth.block_number}")
with open("/workspaces/Quant-Engine/hands/out/WhaleHands.sol/WhaleHands.json") as f:
    art = json.load(f)
abi, bytecode = art["abi"], art["bytecode"]["object"]
print(f"[ARTIFACT] WhaleHands.sol loaded ({len(bytecode)//2} bytes)")
pk = os.getenv("PRIVATE_KEY")
if not pk:
    print("[DRY-RUN] No PRIVATE_KEY set. Set PRIVATE_KEY + RPC_URL to deploy live.")
    sys.exit(0)
acct = w3.eth.account.from_key(pk)
bal = w3.eth.get_balance(acct.address) / 1e18
print(f"[WALLET] {acct.address} | Balance: {bal:.6f} ETH")
if bal < 0.0005:
    print("[STOP] Need at least ~0.0005 ETH (~$1) for Base deployment gas.")
    sys.exit(1)
Contract = w3.eth.contract(abi=abi, bytecode=bytecode)
tx = Contract.constructor().build_transaction({"from": acct.address, "nonce": w3.eth.get_transaction_count(acct.address), "gas": 1500000, "gasPrice": w3.eth.gas_price})
signed = w3.eth.account.sign_transaction(tx, pk)
tx_hash = w3.eth.send_raw_transaction(signed.raw_transaction)
rc = w3.eth.wait_for_transaction_receipt(tx_hash)
print(f"[DEPLOYED!] WhaleHands live at: {rc.contractAddress} | Gas: {rc.gasUsed}")
with open("/workspaces/Quant-Engine/.env", "w") as ef:
    ef.write(f"HANDS_ADDR={rc.contractAddress}\nRPC_URL={rpc}\n")
