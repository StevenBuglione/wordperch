import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/catalog.dart';
import '../../domain/code_commands.dart';
import '../../kit.dart';
import '../../ui/readable_text.dart';
import '../i18n/language.dart';

extension CodePlaceWords on CodePlace {
  String? label(ReaderStrings w) => switch (this) {
    CodePlace.told => null,
    CodePlace.program => w.ownerCodeProgram,
    CodePlace.docker => w.ownerCodeDocker,
    CodePlace.folder => w.ownerCodeFolder,
  };
}

class CodeCommands extends StatefulWidget {
  const CodeCommands(this.api, {required this.builder, super.key});
  final Api api;
  final Widget Function(BuildContext, List<(CodePlace, String)>) builder;

  @override
  State<CodeCommands> createState() => _CodeCommandsState();
}

class _CodeCommandsState extends State<CodeCommands> {
  List<(CodePlace, String)> commands = const [];

  @override
  void initState() {
    super.initState();
    unawaited(ask());
  }

  Future<void> ask() async {
    String? told;
    try {
      told = await Accounts(widget.api).codeCommand();
    } on Object catch (_) {
      told = null;
    }
    if (mounted) setState(() => commands = codeCommands(told));
  }

  @override
  Widget build(BuildContext context) => widget.builder(context, commands);
}

class CodeCommandText extends StatelessWidget {
  const CodeCommandText(this.commands, {super.key});
  final List<(CodePlace, String)> commands;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      for (final (index, (place, command)) in commands.indexed) ...[
        if (index > 0) gap(12),
        if (place.label(context.words) case final label?)
          text(label, 14, color: Tones.of(context).secondary),
        ReadableText(
          command,
          style: TextStyle(
            fontFamily: 'monospace',
            color: Tones.of(context).ink,
          ),
        ),
      ],
    ],
  );
}
