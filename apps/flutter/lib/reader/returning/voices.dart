import '../../data/api/calls.g.dart';
import '../../data/voice_wire.dart' show VoicePurpose;
import '../library_session.dart';

Future<Set<VoicePurpose>> purposesFor(
  LibrarySession session,
  String book,
) async {
  if (!session.reader.canAsk || session.offline) return const {};
  try {
    final found = await ApiCalls(
      session.api,
    ).getVoiceAvailability(book: book, reader: session.reader.id);
    return {
      for (final purpose in VoicePurpose.values)
        if (found.purposes?.contains(purpose.wire) ?? false) purpose,
    };
  } on Object catch (_) {
    return const {};
  }
}
