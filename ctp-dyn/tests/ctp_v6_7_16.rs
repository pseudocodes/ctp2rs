#![cfg(feature = "ctp_v6_7_16")]

use std::mem::{offset_of, size_of};

use ctp2rs::v1alpha1::{
    CThostFtdcInstrTradeLimitField, CThostFtdcQryInstrTradeLimitField,
    CThostFtdcQryMaxOrderVolumeWithPriceField, CThostFtdcTraderApi__bindgen_vtable as TraderVTable,
    CtpError, TraderSpiVTable,
};

#[test]
fn trader_vtable_matches_6_7_16() {
    // 按 20261103 版 ThostFtdcTraderApi.h 的虚函数声明顺序，从 0 开始计数。
    let slot = size_of::<usize>();
    assert_eq!(
        offset_of!(
            TraderVTable,
            CThostFtdcTraderApi_ReqQryMaxOrderVolumeWithPrice
        ),
        34 * slot
    );
    assert_eq!(
        offset_of!(TraderVTable, CThostFtdcTraderApi_ReqQryInstrTradeLimit),
        141 * slot
    );
    assert_eq!(size_of::<TraderVTable>(), 142 * slot);
    assert_eq!(size_of::<TraderSpiVTable>(), 182 * slot);
}

#[test]
fn query_fields_match_6_7_16() {
    assert_eq!(size_of::<CThostFtdcQryMaxOrderVolumeWithPriceField>(), 184);
    assert_eq!(
        offset_of!(CThostFtdcQryMaxOrderVolumeWithPriceField, Price),
        64
    );
    assert_eq!(size_of::<CThostFtdcQryInstrTradeLimitField>(), 90);
    assert_eq!(size_of::<CThostFtdcInstrTradeLimitField>(), 96);
    assert_eq!(
        offset_of!(CThostFtdcInstrTradeLimitField, MinOpenVolume),
        92
    );
}

#[test]
fn parked_order_send_failure() {
    assert!(matches!(
        CtpError::from_code(166),
        CtpError::ParkedorderSendFailed
    ));
}
