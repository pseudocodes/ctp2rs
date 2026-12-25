#![allow(non_upper_case_globals)]

use ctp2rs::v1alpha1::{
    CThostFtdcInputOrderField, THOST_FTDC_D_Buy, THOST_FTDC_D_Sell, THOST_FTDC_OF_Open,
};

#[test]
fn character_constants_match_sdk_fields() {
    let mut order = CThostFtdcInputOrderField {
        Direction: THOST_FTDC_D_Buy,
        ..Default::default()
    };
    order.CombOffsetFlag[0] = THOST_FTDC_OF_Open;

    assert_eq!(order.Direction, THOST_FTDC_D_Buy);
    assert!(matches!(
        order.Direction,
        THOST_FTDC_D_Buy | THOST_FTDC_D_Sell
    ));
    assert_eq!(order.CombOffsetFlag[0].to_ne_bytes(), [b'0']);
}
