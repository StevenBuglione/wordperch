import '../i18n/language.dart';
import 'dart:async';
import 'package:flutter/material.dart';
import '../../data/api.dart';
import '../../kit.dart';
import '../components.dart';
export '../../data/api.dart';
export '../../data/discovery.dart' show items;
export '../../kit.dart';
export '../components.dart';

String dateAt(int? s) => s == null
    ? '—'
    : DateTime.fromMillisecondsSinceEpoch(
        s * 1000,
      ).toLocal().toString().substring(0, 16);
String listText(Object? value) => (value as List? ?? []).join(', ');
List<String> splitWords(String input) => input
    .split(RegExp(r'[,\n]'))
    .map((s) => s.trim())
    .where((s) => s.isNotEmpty)
    .toSet()
    .toList();

Widget section(String name, [String? detail]) => Padding(
  padding: const EdgeInsets.only(top: 24, bottom: 10),
  child: Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      Semantics(header: true, child: text(name, 20, bold: true)),
      if (detail != null) ...[
        gap(5),
        Text(detail, style: const TextStyle(color: muted)),
      ],
    ],
  ),
);
Widget actions(List<Widget> children) => Wrap(
  spacing: 10,
  runSpacing: 6,
  crossAxisAlignment: WrapCrossAlignment.center,
  children: children,
);
Widget panel(List<Widget> children) => Padding(
  padding: const EdgeInsets.only(bottom: 14),
  child: Material(
    color: glass,
    borderRadius: BorderRadius.circular(20),
    clipBehavior: Clip.antiAlias,
    child: Padding(
      padding: const EdgeInsets.all(18),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: children,
      ),
    ),
  ),
);
Future<bool> confirm(
  BuildContext context,
  String title,
  String body,
  String yes,
) async =>
    await showDialog<bool>(
      context: context,
      builder: (c) => AlertDialog(
        title: Text(title),
        content: Text(body),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(c, false),
            child: Text(context.words.commonCancel),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(c, true),
            child: Text(yes),
          ),
        ],
      ),
    ) ??
    false;

/// Keep loaded controls in place on a refresh. Never replay failed writes,
/// even if the mutation succeeded and only the following reload failed.
class OwnerSection extends StatefulWidget {
  const OwnerSection(
    this.api,
    this.operation,
    this.builder, {
    super.key,
    this.poll,
    this.pollWhile,
  });
  final Api api;
  final Operation operation;
  final Widget Function(BuildContext c, Json data, OwnerSectionState page)
  builder;
  final Duration? poll;
  final bool Function(Json data)? pollWhile;
  @override
  State<OwnerSection> createState() => OwnerSectionState();
}

class OwnerSectionState extends State<OwnerSection> {
  Api get api => widget.api;
  Timer? _timer;
  Json? data;
  String? failure;
  bool busy = false;
  int _request = 0;
  @override
  void initState() {
    super.initState();
    reload();
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  Future<void> reload() async {
    if (!mounted || busy) return;
    _timer?.cancel();
    final turn = ++_request;
    try {
      final result = await api.get(widget.operation);
      if (mounted && turn == _request) {
        setState(() {
          data = result;
          failure = null;
        });
      }
    } catch (e) {
      if (mounted && turn == _request) {
        setState(() {
          failure = humanError(e);
          if (e is ApiFailure && [401, 403].contains(e.status)) data = null;
        });
      }
    }
    if (mounted &&
        turn == _request &&
        widget.poll != null &&
        failure == null &&
        (widget.pollWhile?.call(data!) ?? true)) {
      _timer = Timer(widget.poll!, reload);
    }
  }

  Future<bool> change(Future<void> Function() work) async {
    if (!mounted || busy) return false;
    _timer?.cancel();
    _request++;
    setState(() {
      busy = true;
      failure = null;
    });
    try {
      await work();
    } catch (e) {
      if (mounted) toast(context, humanError(e));
      return false;
    } finally {
      if (mounted) {
        setState(() => busy = false);
        await reload();
      }
    }
    return true;
  }

  Future<bool> send(
    Operation op, {
    String? id,
    Json? body,
    Map<String, String>? path,
  }) => change(() async {
    await api.call(
      op,
      path: path ?? (id != null ? {'id': id} : {}),
      body: body,
    );
  });
  @override
  Widget build(BuildContext context) {
    if (data == null) {
      return failure == null
          ? const Center(child: CircularProgressIndicator.adaptive())
          : Notice(failure!, retry: reload);
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (failure != null) Text(failure!),
        if (busy) const LinearProgressIndicator(),
        AbsorbPointer(
          absorbing: busy,
          child: Semantics(
            container: true,
            explicitChildNodes: true,
            child: widget.builder(context, data!, this),
          ),
        ),
      ],
    );
  }
}

class OwnerField {
  const OwnerField(
    this.key,
    this.label, {
    this.value = '',
    this.secret = false,
    this.optional = false,
    this.multiline = false,
    this.hint,
  });
  final String key, label, value;
  final String? hint;
  final bool secret, optional, multiline;
}

Future<Map<String, String>?> ownerForm(
  BuildContext context,
  String title,
  List<OwnerField> fields, {
  String ok = 'Save',
  String? detail,
}) async {
  final values = {for (final f in fields) f.key: f.value};
  return showDialog<Map<String, String>>(
    context: context,
    builder: (c) => StatefulBuilder(
      builder: (c, rebuild) {
        final ready = fields.every(
          (f) => f.optional || values[f.key]!.trim().isNotEmpty,
        );
        return AlertDialog(
          scrollable: true,
          title: Text(title),
          content: SizedBox(
            width: 440,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                if (detail != null) Text(detail),
                for (final f in fields)
                  Padding(
                    padding: const EdgeInsets.only(top: 16),
                    child: TextFormField(
                      key: ValueKey(f.key),
                      initialValue: f.value,
                      obscureText: f.secret,
                      autocorrect: false,
                      enableSuggestions: !f.secret,
                      maxLines: f.multiline ? 5 : 1,
                      decoration: InputDecoration(
                        labelText: f.label,
                        helperText: f.hint,
                        helperMaxLines: 4,
                      ),
                      onChanged: (v) => rebuild(() => values[f.key] = v.trim()),
                    ),
                  ),
              ],
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(c),
              child: Text(context.words.commonCancel),
            ),
            FilledButton(
              onPressed: ready ? () => Navigator.pop(c, values) : null,
              child: Text(ok),
            ),
          ],
        );
      },
    ),
  );
}
