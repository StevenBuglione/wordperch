import 'api.dart';
import '../domain/model_usage.dart';
export '../domain/model_usage.dart';

/// A check reads an existing receipt. It must never dispatch the task again.
class ModelUsage {
  const ModelUsage(this.api, this.reader);
  final Api api;
  final String reader;
  void _personal() {
    if (api.isDisplay) throw const ApiFailure(403, 'reader_required');
  }

  Future<List<ModelReceipt>> list() async {
    _personal();
    final response = await api.call(Operation.readerModelUsage, reader: reader);
    return response.objects.map(ModelReceipt.new).toList();
  }

  Future<ModelReceipt> check(ModelReceipt receipt, {bool? notCharged}) async {
    _personal();
    if (!RegExp(r'^[A-Za-z0-9_-]{1,64}$').hasMatch(receipt.id) ||
        (notCharged == false
            ? receipt.resolution != 'not_charged'
            : !receipt.uncertain)) {
      throw const ApiFailure(400, 'invalid_receipt');
    }
    final result = ModelReceipt(
      (await api.call(
        notCharged == null
            ? Operation.readerModelReceipt
            : Operation.resolveModelReceipt,
        path: {'id': receipt.id},
        reader: reader,
        body: notCharged == null ? null : {'notCharged': notCharged},
      )).object,
    );
    if (result.id != receipt.id) {
      throw const ApiFailure(502, 'receipt_mismatch');
    }
    return result;
  }
}
