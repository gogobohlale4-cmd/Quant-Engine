from web3 import Web3
w3 = Web3(Web3.HTTPProvider("https://mainnet.base.org"))
print("Connected:", w3.is_connected(), "| Block:", w3.eth.block_number, "| Gas Gwei:", round(w3.eth.gas_price/1e9, 5))
abi = [{"inputs":[],"name":"slot0","outputs":[{"type":"uint160"},{"type":"int24"},{"type":"uint16"},{"type":"uint16"},{"type":"uint16"},{"type":"uint8"},{"type":"bool"}],"stateMutability":"view","type":"function"}]
addr = w3.to_checksum_address("0xd0b53d9277642d899df5c87a3966a349a798f224")
p = w3.eth.contract(address=addr, abi=abi)
sqrtP = p.functions.slot0().call()[0]
eth_price = ((sqrtP / (2**96)) ** 2) * 1e12
print(f"Live Base Uniswap V3 ETH/USDC Price: ${eth_price:,.2f}")
