// Manual MTProto service-object declarations, kept separate from mtproto.tl.
// The explicit IDs are protocol constants. These canonical declarations use
// vector<message> (whose canonical text is the official `vector message` form),
// boxed Message for msg_copy, and string for the gzip payload. Published legacy
// variants using %message/%Message or bytes remain documented in
// docs/mtproto-spec-notes.md; they are not silently rewritten here.
//
// These declarations are intentionally not merged into the pinned API registry:
// the API schema already has a different constructor named `message`. The
// stg-wire manual codec uses these wire forms directly and preserves opaque
// Object payloads instead of guessing their lengths.

rpc_result#f35c6d01 req_msg_id:long result:Object = RpcResult;

msg_container#73f1f8dc messages:vector<message> = MessageContainer;
message msg_id:long seqno:int bytes:int body:Object = Message;
msg_copy#e06046b2 orig_message:Message = MessageCopy;

gzip_packed#3072cfa1 packed_data:string = Object;
msgs_ack#62d6b459 msg_ids:Vector<long> = MsgsAck;
