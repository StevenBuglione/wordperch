import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart';

export 'api/models.g.dart' show VoiceReceipt;

class VoiceReceipts {
  const VoiceReceipts(this.api);
  final Api api;

  Future<VoiceReceipt?> find(String id) async {
    try {
      return await ApiCalls(api).getMeVoiceAction(id: id);
    } on ApiFailure catch (failure) {
      if (failure.code == 'voice_action_not_found') return null;
      rethrow;
    }
  }

  Future<VoiceReceipt> undo(String id) =>
      ApiCalls(api).undoMeVoiceAction(id: id);
}
