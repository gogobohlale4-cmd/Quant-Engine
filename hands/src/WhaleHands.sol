// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;
interface IERC20 { function balanceOf(address) external view returns (uint256); function transfer(address, uint256) external returns (bool); function approve(address, uint256) external returns (bool); }
interface IMorpho { function flashLoan(address token, uint256 assets, bytes calldata data) external; }
interface IV3Pool { function swap(address recipient, bool zeroForOne, int256 amountSpecified, uint160 sqrtPriceLimitX96, bytes calldata data) external returns (int256, int256); }
interface IAeroV2 { function getAmountOut(uint256 amountIn, address tokenIn) external view returns (uint256); function swap(uint256 amount0Out, uint256 amount1Out, address to, bytes calldata data) external; }
interface IUniV2 { function token0() external view returns (address); function token1() external view returns (address); function getReserves() external view returns (uint112, uint112, uint32); }
interface IAavePool { function liquidationCall(address collateralAsset, address debtAsset, address user, uint256 debtToCover, bool receiveAToken) external; }
contract WhaleHands {
    address public immutable owner;
    address public constant MORPHO = 0xBBBBBbbBBb9cC5e90e3b3Af64bdAF62C37EEFFCb;
    address public constant AAVE = 0xA238Dd80C259a72e81d7e4664a9801593F98d1c5;
    address private activePool;
    uint256 private unlocked = 1;
    struct Step { uint8 kind; address pool; address tokenIn; bool zeroForOne; }
    constructor() { owner = msg.sender; }
    modifier onlyOwner() { require(msg.sender == owner, "Not owner"); _; }
    modifier lock() { require(unlocked == 1, "Locked"); unlocked = 2; _; unlocked = 1; }
    function _safeTransfer(address token, address to, uint256 val) internal {
        (bool ok, bytes memory ret) = token.call(abi.encodeWithSelector(0xa9059cbb, to, val));
        require(ok && (ret.length == 0 || abi.decode(ret, (bool))), "STF");
    }
    function _forceApprove(address token, address spender, uint256 val) internal {
        (bool ok, bytes memory ret) = token.call(abi.encodeWithSelector(0x095ea7b3, spender, val));
        if (!ok || (ret.length != 0 && !abi.decode(ret, (bool)))) {
            (bool ok0, bytes memory ret0) = token.call(abi.encodeWithSelector(0x095ea7b3, spender, 0));
            require(ok0 && (ret0.length == 0 || abi.decode(ret0, (bool))), "SA0");
            (bool ok1, bytes memory ret1) = token.call(abi.encodeWithSelector(0x095ea7b3, spender, val));
            require(ok1 && (ret1.length == 0 || abi.decode(ret1, (bool))), "SAF");
        }
    }
    function executeArb(address borrowToken, uint256 loanAmount, uint256 minProfit, Step[] calldata steps) external onlyOwner lock {
        uint256 balBefore = IERC20(borrowToken).balanceOf(address(this));
        IMorpho(MORPHO).flashLoan(borrowToken, loanAmount, abi.encode(uint8(0), borrowToken, address(0), address(0), minProfit, steps));
        uint256 profit = IERC20(borrowToken).balanceOf(address(this)) - balBefore;
        if (profit > 0) { _safeTransfer(borrowToken, owner, profit); }
    }
    function executeLiq(address debtAsset, address collateralAsset, address borrower, uint256 debtToCover, uint256 minProfit, Step[] calldata steps) external onlyOwner lock {
        uint256 balBefore = IERC20(debtAsset).balanceOf(address(this));
        IMorpho(MORPHO).flashLoan(debtAsset, debtToCover, abi.encode(uint8(1), debtAsset, collateralAsset, borrower, minProfit, steps));
        uint256 profit = IERC20(debtAsset).balanceOf(address(this)) - balBefore;
        if (profit > 0) { _safeTransfer(debtAsset, owner, profit); }
    }
    function onMorphoFlashLoan(uint256 assets, bytes calldata data) external {
        require(msg.sender == MORPHO, "Not Morpho");
        (uint8 mode, address borrowToken, address colToken, address borrower, uint256 minProfit, Step[] memory steps) = abi.decode(data, (uint8, address, address, address, uint256, Step[]));
        uint256 currentAmount = assets;
        if (mode == 1) {
            uint256 colBefore = IERC20(colToken).balanceOf(address(this));
            _forceApprove(borrowToken, AAVE, assets);
            IAavePool(AAVE).liquidationCall(colToken, borrowToken, borrower, assets, false);
            _forceApprove(borrowToken, AAVE, 0);
            currentAmount = IERC20(colToken).balanceOf(address(this)) - colBefore;
        }
        if (mode == 0 || colToken != borrowToken) {
            for (uint256 i = 0; i < steps.length; i++) {
                Step memory s = steps[i];
                if (s.kind == 0) {
                    uint160 limit = s.zeroForOne ? 4295128740 : 1461446703485210103287273052203988822378723970341;
                    activePool = s.pool;
                    (int256 a0, int256 a1) = IV3Pool(s.pool).swap(address(this), s.zeroForOne, int256(currentAmount), limit, abi.encode(s.tokenIn));
                    activePool = address(0);
                    currentAmount = uint256(-(s.zeroForOne ? a1 : a0));
                } else {
                    currentAmount = _v2Swap(s, currentAmount);
                }
            }
        }
        require(IERC20(borrowToken).balanceOf(address(this)) >= assets + minProfit, "No profit");
        _forceApprove(borrowToken, MORPHO, assets);
    }
    function _v2Swap(Step memory s, uint256 amountIn) internal returns (uint256) {
        address tOut = s.zeroForOne ? IUniV2(s.pool).token1() : IUniV2(s.pool).token0();
        uint256 pBefore = IERC20(s.tokenIn).balanceOf(s.pool);
        _safeTransfer(s.tokenIn, s.pool, amountIn);
        uint256 actualIn = IERC20(s.tokenIn).balanceOf(s.pool) - pBefore;
        uint256 out;
        if (s.kind == 1) {
            out = IAeroV2(s.pool).getAmountOut(actualIn, s.tokenIn);
        } else {
            (uint112 r0, uint112 r1, ) = IUniV2(s.pool).getReserves();
            (uint256 rIn, uint256 rOut) = s.zeroForOne ? (uint256(r0), uint256(r1)) : (uint256(r1), uint256(r0));
            uint256 inFee = actualIn * 997;
            out = (inFee * rOut) / (rIn * 1000 + inFee);
        }
        uint256 myBefore = IERC20(tOut).balanceOf(address(this));
        (uint256 o0, uint256 o1) = s.zeroForOne ? (uint256(0), out) : (out, uint256(0));
        IAeroV2(s.pool).swap(o0, o1, address(this), "");
        return IERC20(tOut).balanceOf(address(this)) - myBefore;
    }
    function uniswapV3SwapCallback(int256 amount0Delta, int256 amount1Delta, bytes calldata data) external { _v3Pay(amount0Delta, amount1Delta, data); }
    function pancakeV3SwapCallback(int256 amount0Delta, int256 amount1Delta, bytes calldata data) external { _v3Pay(amount0Delta, amount1Delta, data); }
    function _v3Pay(int256 amount0Delta, int256 amount1Delta, bytes calldata data) internal {
        require(msg.sender == activePool && activePool != address(0), "Bad pool");
        address tokenIn = abi.decode(data, (address));
        uint256 amountToPay = amount0Delta > 0 ? uint256(amount0Delta) : uint256(amount1Delta);
        _safeTransfer(tokenIn, msg.sender, amountToPay);
    }
    function rescueERC20(address token) external onlyOwner {
        uint256 bal = IERC20(token).balanceOf(address(this));
        if (bal > 0) { _safeTransfer(token, owner, bal); }
    }
    function rescueETH() external onlyOwner {
        uint256 bal = address(this).balance;
        if (bal > 0) { (bool ok, ) = payable(owner).call{value: bal}(""); require(ok, "ETH fail"); }
    }
    receive() external payable {}
}
