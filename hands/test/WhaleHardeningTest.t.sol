// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;
import {Test} from "forge-std/Test.sol";
import {console2} from "forge-std/console2.sol";
import {WhaleHands, IERC20, IAeroV2} from "../src/WhaleHands.sol";
contract WhaleHardeningTest is Test {
    address constant USDC = 0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913;
    address constant WETH = 0x4200000000000000000000000000000000000006;
    address constant AERO_CL = 0xb2cc224c1c9feE385f8ad6a55b4d94E92359DC59;
    address constant AERO_V2 = 0xcDAC0d6c6C59727a65F871236188350531885C43;
    WhaleHands hands;
    function setUp() public { hands = new WhaleHands(); }
    function test_AeroCLCallbackWorks() public {
        address whale = address(0xBEEF3);
        deal(USDC, whale, 150_000e6);
        vm.startPrank(whale);
        uint256 ethOut = IAeroV2(AERO_V2).getAmountOut(150_000e6, USDC);
        require(IERC20(USDC).transfer(AERO_V2, 150_000e6), "wx");
        IAeroV2(AERO_V2).swap(ethOut, 0, whale, "");
        vm.stopPrank();
        WhaleHands.Step[] memory steps = new WhaleHands.Step[](2);
        steps[0] = WhaleHands.Step({kind: 0, pool: AERO_CL, tokenIn: USDC, zeroForOne: false});
        steps[1] = WhaleHands.Step({kind: 1, pool: AERO_V2, tokenIn: WETH, zeroForOne: true});
        uint256 b0 = IERC20(USDC).balanceOf(address(this));
        hands.executeArb(USDC, 25_000e6, 1_000e6, steps);
        uint256 prof = (IERC20(USDC).balanceOf(address(this)) - b0) / 1e6;
        console2.log("AeroCL Callback Arb Profit ($):", prof);
        assertGt(prof, 1000);
    }
    function test_RescueERC20AndETH() public {
        deal(USDC, address(hands), 500e6);
        vm.deal(address(hands), 1e18);
        vm.prank(address(0x999));
        vm.expectRevert("Not owner");
        hands.rescueERC20(USDC);
        uint256 u0 = IERC20(USDC).balanceOf(address(this));
        uint256 e0 = address(this).balance;
        hands.rescueERC20(USDC);
        hands.rescueETH();
        assertEq(IERC20(USDC).balanceOf(address(this)) - u0, 500e6);
        assertEq(address(this).balance - e0, 1e18);
    }
    receive() external payable {}
}
