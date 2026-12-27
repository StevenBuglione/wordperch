import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/reading_models.dart';
import '../../domain/wire_values.dart';
import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'connect_here.dart';
import 'model_guide.dart';

String missingAccount(ReaderStrings words, String? name) =>
    name == null ? words.aiAccountMissingUnnamed : words.aiAccountMissing(name);

class MissingAccount extends StatelessWidget {
  const MissingAccount(
    this.name, {
    required this.choose,
    required this.reset,
    this.onPhone = false,
    this.size = 16,
    super.key,
  });
  final String? name;
  final VoidCallback? choose, reset;
  final bool onPhone;
  final double size;

  @override
  Widget build(BuildContext context) {
    final w = context.words, line = missingAccount(w, name);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      spacing: 10,
      children: [
        Semantics(
          liveRegion: true,
          child: text(
            onPhone ? '$line ${w.aiAccountMissingOnPhone}' : line,
            size,
            color: Tones.of(context).secondary,
            height: 1.4,
            phone: PhoneText.second,
          ),
        ),
        if (!onPhone)
          Wrap(
            spacing: 10,
            runSpacing: 8,
            children: [
              if (choose case final run?)
                action(w.aiAccountChooseAnother, null, run, primary: true),
              if (reset case final run?)
                action(w.settingsReset, null, run, flat: true),
            ],
          ),
      ],
    );
  }
}

class PickedAccount extends StatefulWidget {
  const PickedAccount(
    this.session,
    this.task, {
    required this.changed,
    required this.otherwise,
    this.size = 16,
    super.key,
  });
  final LibrarySession session;
  final String task;
  final VoidCallback changed;
  final Widget otherwise;
  final double size;
  @override
  State<PickedAccount> createState() => _PickedAccountState();
}

class _PickedAccountState extends State<PickedAccount> {
  late final store = ReadingModels(
    widget.session.api,
    widget.session.reader.id,
  );
  late Future<ModelSettings> state = store.read();

  Future<void> _save(ModelSettings from, Json change) async {
    try {
      await store.save(from, change);
      if (mounted) widget.changed();
    } on Object catch (error) {
      if (!mounted) return;
      toast(context, humanError(error));
      setState(() {
        state = store.read();
      });
    }
  }

  Future<void> _choose(ModelSettings from) async {
    if (!from.connected) {
      await connectAnAccount(context, widget.session);
      if (mounted) widget.changed();
      return;
    }
    final own = from.tasks.containsKey(widget.task) ? widget.task : null;
    final id = await chooseModel(context, from, own);
    if (id != null && mounted) await _save(from, from.choose(own, id));
  }

  @override
  Widget build(BuildContext context) => FutureBuilder<ModelSettings>(
    future: state,
    builder: (context, found) {
      final settings = found.data;
      if (settings == null && !found.hasError) return const SizedBox.shrink();
      final wanted = settings?.running(widget.task).wanted;
      if (settings == null || wanted == null) return widget.otherwise;
      return MissingAccount(
        settings.find(wanted)?.service,
        choose: () => unawaited(_choose(settings)),
        reset: () => unawaited(_save(settings, settings.forget(widget.task))),
        onPhone: widget.session.api.isDisplay || displayOf(context).couch,
        size: widget.size,
      );
    },
  );
}

Future<void> chooseAccount(
  BuildContext context,
  LibrarySession session, [
  String task = 'ask',
]) async {
  final settings = await ReadingModels(session.api, session.reader.id).read();
  if (!context.mounted || settings.running(task).wanted == null) return;
  await showPanel<void>(
    context,
    Builder(
      builder: (panel) => Padding(
        padding: const EdgeInsets.symmetric(vertical: 8),
        child: PickedAccount(
          session,
          task,
          changed: () => Navigator.pop(panel),
          otherwise: const SizedBox.shrink(),
        ),
      ),
    ),
  );
}
