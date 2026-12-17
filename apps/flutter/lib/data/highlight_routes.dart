import '../domain/highlight_target.dart';
import 'api.dart';
import 'computer_links.dart';
import 'personal.dart';
import 'study.dart';

typedef PersonalModel = ({int slot, String title});
typedef HighlightRoutes = ({
  List<Choice> choices,
  List<PersonalModel> accounts,
  bool setup,
});
const _empty = (choices: <Choice>[], accounts: <PersonalModel>[], setup: false);
const _changed = ApiFailure(409, 'intelligence_conflict');

bool _unclaimed(Json data) =>
    data['highlightChoices'] == null ||
    data['highlightChoices'] is List &&
        (data['highlightChoices'] as List).isEmpty;

/// Caller has a note ID and the meaning lens. Never mix a managed sample
/// with a regular account slot, even when both return the same display name.
Future<HighlightRoutes> highlightRoutes(
  Study study,
  Json data,
  String quote,
) async {
  if (study.api.isDisplay || data['bookPrivate'] == true) return _empty;
  final local = study.api.personal;
  final choices = highlightChoices(data);
  if (choices.isNotEmpty) {
    final target = HighlightTarget.of(choices.first.id)!;
    if (target == HighlightTarget.practice) {
      return (choices: choices, accounts: _empty.accounts, setup: false);
    }
    if (!target.fixed ||
        local == null ||
        !local.sampleOnly ||
        quote != samplePassage) {
      return _empty;
    }
    final status = await local.command(
      study.reader,
      PersonalProvider.chatgpt,
      PersonalAction.status,
    );
    if (status.state != 'PLAN' ||
        status.ended ||
        status.sample != (target.live ? 'NOTES_PLAN' : 'NOTES_PRACTICE')) {
      return _empty;
    }
    return (choices: choices, accounts: _empty.accounts, setup: false);
  }
  if (local == null ||
      !local.passages ||
      local.sampleOnly ||
      data['personalPassages'] != true ||
      !_unclaimed(data) ||
      quote.length < 12 ||
      quote.length > 450) {
    return _empty;
  }
  final accounts = <PersonalModel>[];
  for (var slot = 0; slot < PersonalProvider.chatgpt.slots; slot++) {
    final status = await local.command(
      study.reader,
      PersonalProvider.chatgpt,
      PersonalAction.status,
      slot: slot,
    );
    if (status.state == 'PLAN' && status.preferred != null) {
      accounts.add((slot: slot, title: status.preferred!));
    }
  }
  return (choices: _empty.choices, accounts: accounts, setup: accounts.isEmpty);
}

/// Bind one use of the selected model to the study operation, then recheck
/// book privacy and the model returned for that exact pairing. Only the
/// connector can obtain the passage from the signed request and ask approval.
Future<StudyPage> explainPersonal(
  Study study,
  StudyRun run,
  String note,
  Json source,
  PersonalModel model,
) async {
  final api = study.api, reader = study.reader;
  final local = api.personal;
  final quote = source['quote'] as String;
  if (api.isDisplay ||
      local == null ||
      !local.passages ||
      local.sampleOnly ||
      quote.length < 12 ||
      quote.length > 450) {
    throw _changed;
  }
  final links = ComputerLinks(api, reader);
  Future<Json> check() async {
    final value = await api.get(
      Operation.readerIntelligence,
      reader: reader,
      query: {'book': study.book},
    );
    if (run.stopped ||
        value['personalPassages'] != true ||
        value['bookPrivate'] == true) {
      throw _changed;
    }
    return value;
  }

  final initial = await check();
  if (!_unclaimed(initial)) throw _changed;
  final ticket = await links.pairing(start: true);
  String? linked;
  bool complete = false;
  Future<void> release() async {
    try {
      await local
          .passage(reader, model.slot, run.id, PassageStep.stop)
          .timeout(const Duration(seconds: 1));
    } on Object {
      // Still remove an incomplete pairing when its helper has closed.
    }
    final id = linked;
    if (id == null) {
      await links.cancel(ticket);
    } else if ((await links.devices()).any((d) => d.id == id && !d.closed)) {
      await links.disconnect(id);
    }
  }

  try {
    if (run.stopped) throw _changed;
    final grant = await local.passage(
      reader,
      model.slot,
      run.id,
      PassageStep.enroll,
      code: ticket.code,
    );
    if (run.stopped) throw _changed;
    final device = await links.confirm((
      code: ticket.code,
      confirmation: grant.confirmation,
      kind: ticket.kind,
    ));
    if (device.id != grant.device || device.kind != 'personal-passage') {
      throw _changed;
    }
    linked = device.id;
    if (run.stopped ||
        (await local.passage(
              reader,
              model.slot,
              run.id,
              PassageStep.start,
            )).device !=
            linked) {
      throw _changed;
    }
    final next = await check(), choices = highlightChoices(next);
    if (next['bookRevision'] != initial['bookRevision'] ||
        choices.length != 1 ||
        !HighlightTarget.personal.accepts(choices.single) ||
        choices.single.label != model.title) {
      throw _changed;
    }
    final answer = await run.highlight(note, source, choices.single);
    complete = true;
    return answer;
  } finally {
    if (!complete) {
      try {
        await release().timeout(const Duration(seconds: 3));
      } on Object {
        // The one-use link also expires at the server.
      }
    }
  }
}
