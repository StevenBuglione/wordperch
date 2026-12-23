import 'package:material_ui/material_ui.dart';

import '../../ui/reader_sheet.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'common.dart';

typedef DecisionPoint = ({String title, String text});

Future<bool> showDecision(
  BuildContext context,
  String title,
  List<String> parts,
  String confirm, {
  List<DecisionPoint> points = const [],
}) async {
  final agreed = await showReaderSheet<bool>(
    context: context,
    rounded: true,
    backgroundColor: Tones.of(context).raised,
    constraints: const BoxConstraints(maxWidth: UiSize.sheet),
    builder: (_) => DecisionSheet(title, parts, confirm, points: points),
  );
  return agreed ?? false;
}

class DecisionSheet extends StatefulWidget {
  const DecisionSheet(
    this.title,
    this.parts,
    this.confirm, {
    this.points = const [],
    super.key,
  });
  final String title, confirm;
  final List<String> parts;
  final List<DecisionPoint> points;

  @override
  State<DecisionSheet> createState() => _DecisionSheetState();
}

class _DecisionSheetState extends State<DecisionSheet> {
  final _scroll = ScrollController();
  bool _more = false;

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  bool _measure(ScrollMetrics metrics) {
    final more = metrics.extentAfter > 1;
    if (more != _more) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) setState(() => _more = more);
      });
    }
    return false;
  }

  Widget _words() => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Semantics(header: true, child: text(widget.title, 23, bold: true)),
      for (final part in widget.parts) ...[
        gap(12),
        text(part, PhoneType.row, tracking: -.12, height: 1.35),
      ],
      for (final point in widget.points) ...[
        gap(18),
        MergeSemantics(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              text(
                point.title,
                PhoneType.row,
                weight: FontWeight.w600,
                tracking: -.12,
              ),
              gap(3),
              text(
                point.text,
                PhoneType.heading,
                color: muted,
                tracking: -.1,
                height: 1.35,
              ),
            ],
          ),
        ),
      ],
    ],
  );

  Widget _choices() => Padding(
    padding: const EdgeInsets.fromLTRB(22, 14, 22, 12),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        FilledButton(
          onPressed: () => Navigator.pop(context, true),
          child: Text(widget.confirm),
        ),
        gap(4),
        TextButton(
          onPressed: () => Navigator.pop(context, false),
          child: Text(context.words.commonCancel),
        ),
      ],
    ),
  );

  @override
  Widget build(BuildContext context) => SafeArea(
    top: false,
    child: Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        const Padding(padding: EdgeInsets.only(bottom: 12), child: SheetGrip()),
        Flexible(
          child: NotificationListener<ScrollMetricsNotification>(
            onNotification: (found) => _measure(found.metrics),
            child: NotificationListener<ScrollUpdateNotification>(
              onNotification: (found) => _measure(found.metrics),
              child: Scrollbar(
                controller: _scroll,
                thumbVisibility: _more,
                child: SingleChildScrollView(
                  controller: _scroll,
                  padding: const EdgeInsets.fromLTRB(22, 0, 22, 16),
                  child: _words(),
                ),
              ),
            ),
          ),
        ),
        SizedBox(
          height: 1,
          width: double.infinity,
          child: ColoredBox(
            color: Tones.of(context).ink.withValues(alpha: _more ? .18 : 0),
          ),
        ),
        _choices(),
      ],
    ),
  );
}
