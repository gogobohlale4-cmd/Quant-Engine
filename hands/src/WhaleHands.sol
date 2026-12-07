// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;
interface IERC20 { function balanceOf(address) external view returns (uint256); function transfer(address, uint256) external returns (bool); function approve(address, uint256) external returns (bool); }
interface IMorpho { function flashLoan(address token, uint256 assets, bytes calldata data) external; }
interface IV3Pool { function swap(address recipient, bool zeroForOne, int256 amountSpecified, uint160 sqrtPriceLimitX96, bytes calldata data) external returns (int256, int256); }
interface IAeroV2 { function getAmountOut(uint256 amountIn, address tokenIn) external view returns (uint256); function swap(uint256 amount0Out, uint256 amount1Out, address to, bytes calldata data) external; }
interface IAavePool { function liquidationCall(address collateralAsset, address debtAsset, address user, uint256 debtToCover, bool receiveAToken) external; }
contract WhaleHands {
    address public immutable owner;
    address public constant MORPHO = 0xBBBBBbbBBb9cC5e90e3b3Af64bdAF62C37EEFFCb;
    address public constant AAVE = 0xA238Dd80C259a72e81d7e4664a9801593F98d1c5;
    address private activePool;
    struct Step { uint8 kind; address pool; address tokenIn; bool zeroForOne; }
    constructor() { owner = msg.sender; }
    modifier onlyOwner() { require(msg.sender == owner, "Not owner"); _; }
    function executeArb(address borrowToken, uint256 loanAmount, uint256 minProfit, Step[] calldata steps) external onlyOwner {
        uint256 balBefore = IERC20(borrowToken).balanceOf(address(this));
        IMorpho(MORPHO).flashLoan(borrowToken, loanAmount, abi.encode(uint8(0), borrowToken, address(0), address(0), minProfit, steps));
        uint256 profit = IERC20(borrowToken).balanceOf(address(this)) - balBefore;
        if (profit > 0) { require(IERC20(borrowToken).transfer(owner, profit), "Pay fail"); }
    }
    function executeLiq(address debtAsset, address collateralAsset, address borrower, uint256 debtToCover, uint256 minProfit, Step[] calldata steps) external onlyOwner {
        uint256 balBefore = IERC20(debtAsset).balanceOf(address(this));
        IMorpho(MORPHO).flashLoan(debtAsset, debtToCover, abi.encode(uint8(1), debtAsset, collateralAsset, borrower, minProfit, steps));
        uint256 profit = IERC20(debtAsset).balanceOf(address(this)) - balBefore;
        if (profit > 0) { require(IERC20(debtAsset).transfer(owner, profit), "Pay fail"); }
    }
    function onMorphoFlashLoan(uint256 assets, bytes calldata data) external {
        require(msg.sender == MORPHO, "Not Morpho");
        (uint8 mode, address borrowToken, address colToken, address borrower, uint256 minProfit, Step[] memory steps) = abi.decode(data, (uint8, address, address, address, uint256, Step[]));
        uint256 currentAmount = assets;
        if (mode == 1) {
            uint256 colBefore = IERC20(colToken).balanceOf(address(this));
            require(IERC20(borrowToken).approve(AAVE, assets), "Aave app");
            IAavePool(AAVE).liquidationCall(colToken, borrowToken, borrower, assets, false);
            require(IERC20(borrowToken).approve(AAVE, 0), "Aave clr");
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
                    uint256 out = IAeroV2(s.pool).getAmountOut(currentAmount, s.tokenIn);
                    require(IERC20(s.tokenIn).transfer(s.pool, currentAmount), "V2 xfer");
                    (uint256 o0, uint256 o1) = s.zeroForOne ? (uint256(0), out) : (out, uint256(0));
                    IAeroV2(s.pool).swap(o0, o1, address(this), "");
                    currentAmount = out;
                }
            }
        }
        require(IERC20(borrowToken).balanceOf(address(this)) >= assets + minProfit, "No profit");
        require(IERC20(borrowToken).approve(MORPHO, assets), "App fail");
    }
    function uniswapV3SwapCallback(int256 amount0Delta, int256 amount1Delta, bytes calldata data) external { _v3Pay(amount0Delta, amount1Delta, data); }
    function pancakeV3SwapCallback(int256 amount0Delta, int256 amount1Delta, bytes calldata data) external { _v3Pay(amount0Delta, amount1Delta, data); }
    function _v3Pay(int256 amount0Delta, int256 amount1Delta, bytes calldata data) internal {
        require(msg.sender == activePool && activePool != address(0), "Bad pool");
        address tokenIn = abi.decode(data, (address));
        uint256 amountToPay = amount0Delta > 0 ? uint256(amount0Delta) : uint256(amount1Delta);
        require(IERC20(tokenIn).transfer(msg.sender, amountToPay), "V3 pay");
    }
    receive() external payable {}
}
