//! Types that the system knows.

/// Members of the instructions that have an instance. Those with a line in front are
/// for the simulator alone.
pub(super) const SYSTEM: &[(&str, &str, &str)] = &[
    ("IEC_TIMER", "TON", "_ST DInt,PT Time,ET Time,_RU Bool,IN Bool,Q Bool,R Bool,_IN Bool,_K1 Bool,_K2 Bool"),
    ("TON_TIME", "TON", "_ST DInt,PT Time,ET Time,_RU Bool,IN Bool,Q Bool,R Bool,_IN Bool,_K1 Bool,_K2 Bool"),
    ("TOF_TIME", "TOF", "_ST DInt,PT Time,ET Time,_RU Bool,IN Bool,Q Bool,R Bool,_IN Bool,_K1 Bool,_K2 Bool"),
    ("TP_TIME", "TP", "_ST DInt,PT Time,ET Time,_RU Bool,IN Bool,Q Bool,R Bool,_IN Bool,_K1 Bool,_K2 Bool"),
    ("TONR_TIME", "TONR", "_ST DInt,PT Time,ET Time,_RU Bool,IN Bool,Q Bool,R Bool,_IN Bool,_K1 Bool,_K2 Bool"),
    ("IEC_LTIMER", "TON", "_ST DInt,PT LTime,ET LTime,_RU Bool,IN Bool,Q Bool,R Bool,_IN Bool,_K1 Bool,_K2 Bool"),
    ("TON_LTIME", "TON", "_ST DInt,PT LTime,ET LTime,_RU Bool,IN Bool,Q Bool,R Bool,_IN Bool,_K1 Bool,_K2 Bool"),
    ("TOF_LTIME", "TOF", "_ST DInt,PT LTime,ET LTime,_RU Bool,IN Bool,Q Bool,R Bool,_IN Bool,_K1 Bool,_K2 Bool"),
    ("TP_LTIME", "TP", "_ST DInt,PT LTime,ET LTime,_RU Bool,IN Bool,Q Bool,R Bool,_IN Bool,_K1 Bool,_K2 Bool"),
    ("TONR_LTIME", "TONR", "_ST DInt,PT LTime,ET LTime,_RU Bool,IN Bool,Q Bool,R Bool,_IN Bool,_K1 Bool,_K2 Bool"),
    ("R_TRIG", "R_TRIG", "CLK Bool,Q Bool,_M Bool"),
    ("F_TRIG", "F_TRIG", "CLK Bool,Q Bool,_M Bool"),
    ("DTL", "", "YEAR UInt,MONTH USInt,DAY USInt,WEEKDAY USInt,HOUR USInt,MINUTE USInt,SECOND USInt,NANOSECOND UDInt"),
    ("GEOADDR", "", "HWTYPE UInt,AREA UInt,IOSYSTEM UInt,STATION UInt,SLOT UInt,SUBSLOT UInt"),
    ("G7_StepPlus", "", "X Bool,S1 Bool,S0 Bool,LA Bool,L1 Bool,L0 Bool,VA Bool,V1 Bool,V0 Bool,RA Bool,R1 Bool,AA Bool,A1 Bool,SNO Int,T Time,U Time,T_MAX Time,T_WARN Time,_ST DInt,_US DInt"),
    ("G7_TransitionPlus", "", "TV Bool,TT Bool,TS Bool,CF_IV Bool,TNO Int"),
    ("TCON_Param", "", "block_length UInt,id Word,connection_type Byte,active_est Bool,local_device_id Byte,local_tsap_id_len Byte,rem_subnet_id_len Byte,rem_staddr_len Byte,rem_tsap_id_len Byte,next_staddr_len Byte,local_tsap_id Array[1..16] of Byte,rem_subnet_id Array[1..6] of USInt,rem_staddr Array[1..6] of USInt,rem_tsap_id Array[1..16] of Byte,next_staddr Array[1..6] of Byte,spare Word"),
    ("IF_CONF_v4", "", "Id UInt,Length UInt,Mode UInt,InterfaceAddress IP_V4,SubnetMask IP_V4,DefaultRouter IP_V4"),
    ("IP_V4", "", "ADDR Array[1..4] of Byte"),
    ("TADDR_Param", "", "REM_IP_ADDR Array[1..4] of USInt,REM_PORT_NR UInt,RESERVED Word"),
    ("TCON_IP_v4", "", "InterfaceId UInt,ID Word,ConnectionType Byte,ActiveEstablished Bool,RemoteAddress IP_V4,RemotePort UInt,LocalPort UInt"),
    ("F_SYSINFO", "", "MODE Bool,TCYC_CURR DInt,TCYC_LONG DInt,TRTG_CURR DInt,TRTG_LONG DInt,T1RTG_CURR DInt,T1RTG_LONG DInt,F_PROG_SIG DWord,F_PROG_DAT DTL,F_RTG_SIG DWord"),
    // What the safety program knows of a module with safe channels.
    ("F_IO", "", "PASS_ON Bool,ACK_NEC Bool=TRUE,ACK_REI Bool,IPAR_EN Bool,PASS_OUT Bool,QBAD Bool,ACK_REQ Bool,IPAR_OK Bool,DIAG Byte,DISABLE Bool,DISABLED Bool"),
    ("TCON", "TCON", "REQ Bool,ID Word,DONE Bool,BUSY Bool,ERROR Bool,STATUS Word"),
    ("TDISCON", "TDISCON", "REQ Bool,ID Word,DONE Bool,BUSY Bool,ERROR Bool,STATUS Word"),
    ("TSEND", "TSEND", "REQ Bool,ID Word,LEN UDInt,DONE Bool,BUSY Bool,ERROR Bool,STATUS Word"),
    ("TRCV", "TRCV", "EN_R Bool,ID Word,LEN UDInt,ADHOC Bool,NDR Bool,BUSY Bool,ERROR Bool,STATUS Word,RCVD_LEN UDInt"),
    ("TSEND_C", "TSEND_C", "REQ Bool,CONT Bool,LEN UDInt,COM_RST Bool,DONE Bool,BUSY Bool,ERROR Bool,STATUS Word"),
    ("TRCV_C", "TRCV_C", "EN_R Bool,CONT Bool,LEN UDInt,ADHOC Bool,COM_RST Bool,DONE Bool,BUSY Bool,ERROR Bool,STATUS Word,RCVD_LEN UDInt"),
    ("TUSEND", "TUSEND", "REQ Bool,ID Word,LEN UDInt,DONE Bool,BUSY Bool,ERROR Bool,STATUS Word"),
    ("TURCV", "TURCV", "EN_R Bool,ID Word,LEN UDInt,NDR Bool,BUSY Bool,ERROR Bool,STATUS Word,RCVD_LEN UDInt"),
    ("PUT", "PUT", "REQ Bool,ID Word,DONE Bool,ERROR Bool,STATUS Word"),
    ("GET", "GET", "REQ Bool,ID Word,NDR Bool,ERROR Bool,STATUS Word"),
    ("USEND", "USEND", "REQ Bool,ID Word,R_ID DWord,DONE Bool,ERROR Bool,STATUS Word"),
    ("URCV", "URCV", "EN_R Bool,ID Word,R_ID DWord,NDR Bool,ERROR Bool,STATUS Word"),
    ("BSEND", "BSEND", "REQ Bool,R Bool,ID Word,R_ID DWord,LEN Word,DONE Bool,ERROR Bool,STATUS Word"),
    ("BRCV", "BRCV", "EN_R Bool,ID Word,R_ID DWord,LEN Word,NDR Bool,ERROR Bool,STATUS Word"),
    ("RDREC", "RDREC", "REQ Bool,ID UInt,INDEX DInt,MLEN UInt,VALID Bool,BUSY Bool,ERROR Bool,STATUS DWord,LEN UInt"),
    ("WRREC", "WRREC", "REQ Bool,ID UInt,INDEX DInt,LEN UInt,DONE Bool,BUSY Bool,ERROR Bool,STATUS DWord"),
    ("RALRM", "RALRM", "MODE Int,F_ID UInt,MLEN UInt,NEW Bool,STATUS DWord,ID UInt,LEN UInt"),
    ("Get_Name", "Get_Name", "LADDR UInt,STATION_NR UInt,DONE Bool,BUSY Bool,ERROR Bool,LEN DInt,STATUS Word"),
    ("GetStationInfo", "GetStationInfo", "REQ Bool,LADDR UInt,DETAIL UInt,MODE UInt,DONE Bool,BUSY Bool,ERROR Bool,STATUS Word"),
    ("GetChecksum", "GetChecksum", "Scope UInt,Done Bool,Busy Bool,Error Bool,Status Word"),
    ("Receive_P2P", "Receive_P2P", "PORT UInt,NDR Bool,ERROR Bool,STATUS Word,LENGTH UInt"),
    ("Receive_Reset", "Receive_Reset", "REQ Bool,PORT UInt,DONE Bool,ERROR Bool,STATUS Word"),
    ("Send_P2P", "Send_P2P", "REQ Bool,PORT UInt,LENGTH UInt,DONE Bool,ERROR Bool,STATUS Word"),
    ("Program_Alarm", "Program_Alarm", "SIG Bool,TIMESTAMP LDT,Error Bool,Status Word"),
    // Instructions of STEP 7 Safety.
    ("ESTOP1", "ESTOP1", "E_STOP Bool,ACK_NEC Bool=TRUE,ACK Bool,TIME_DEL Time,Q Bool,Q_DELAY Bool,ACK_REQ Bool,DIAG Byte,_OLD Bool,_ACK Bool,_ST DInt"),
    ("FDBACK", "FDBACK", "ON Bool,FEEDBACK Bool,QBAD_FIO Bool,ACK_NEC Bool=TRUE,ACK Bool,FDB_TIME Time,Q Bool,ERROR Bool,ACK_REQ Bool,DIAG Byte,_RUN Bool,_ACK Bool,_ST DInt"),
    ("SFDOOR", "SFDOOR", "IN1 Bool,IN2 Bool,QBAD_IN1 Bool,QBAD_IN2 Bool,OPEN_NEC Bool=TRUE,ACK_NEC Bool=TRUE,ACK Bool,Q Bool,ACK_REQ Bool,DIAG Byte,_OPENED Bool,_ACK Bool,_RAN Bool,_WAS Bool"),
    ("ACK_GL", "ACK_GL", "ACK_GLOB Bool"),
    ("TWO_H_EN", "TWO_H_EN", "IN1 Bool,IN2 Bool,ENABLE Bool,DISCTIME Time,Q Bool,DIAG Byte,_ST DInt,_RU Bool,_BAD Bool,_LATE Bool"),
    ("ACK_OP", "ACK_OP", "ACK_ID Int=9,IN Int,OUT Bool,Q Bool,DIAG Byte"),
    ("TWO_HAND", "TWO_HAND", "IN1 Bool,IN2 Bool,DISCTIME Time,Q Bool,_ST DInt,_RU Bool,_BAD Bool,_LATE Bool"),
    ("EV1oo2DI", "EV1oo2DI", "IN1 Bool,IN2 Bool,QBAD_IN1 Bool,QBAD_IN2 Bool,DISCTIME Time,ACK_NEC Bool=TRUE,ACK Bool,Q Bool,ACK_REQ Bool,DISC_FLT Bool,DIAG Byte,_ST DInt,_RU Bool,_ACK Bool,_OLD Bool"),
];

/// The type of the instance of an instruction in a box, for example `TON_TIME`.
pub fn instance_type(instruction: &str, kind: &str) -> String {
    let kind = if kind.is_empty() { "Time" } else { kind };
    match instruction.to_ascii_uppercase().as_str() {
        name @ ("TON" | "TOF" | "TP" | "TONR") => format!("{name}_{}", kind.to_uppercase()),
        name @ ("CTU" | "CTD" | "CTUD") => match kind {
            "Time" => format!("{name}_INT"),
            kind => format!("{name}_{}", kind.to_uppercase()),
        },
        _ => instruction.to_string(),
    }
}
