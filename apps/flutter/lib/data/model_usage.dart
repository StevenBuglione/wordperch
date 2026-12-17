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

  Future<ModelReceipt?> answer(String operation) async {
    _personal();
    try {
      return await _receipt(operation, null);
    } on ApiFailure catch (e) {
      if (e.code == 'intelligence_receipt_not_found') return null;
      rethrow;
    }
  }

  Future<ModelReceipt> check(ModelReceipt receipt, {bool? notCharged}) async {
    _personal();
    if (notCharged == false
        ? receipt.resolution != 'not_charged'
        : !receipt.uncertain) {
      throw const ApiFailure(400, 'invalid_receipt');
    }
    return _receipt(receipt.id, notCharged);
  }

  Future<ModelReceipt> _receipt(String id, bool? notCharged) async {
    if (!RegExp(r'^[A-Za-z0-9_-]{1,64}$').hasMatch(id)) {
      throw const ApiFailure(400, 'invalid_receipt');
    }
    final result = ModelReceipt(
      (await api.call(
        notCharged == null
            ? Operation.readerModelReceipt
            : Operation.resolveModelReceipt,
        path: {'id': id},
        reader: reader,
        body: notCharged == null ? null : {'notCharged': notCharged},
      )).object,
    );
    if (result.id != id) {
      throw const ApiFailure(502, 'receipt_mismatch');
    }
    return result;
  }
}
