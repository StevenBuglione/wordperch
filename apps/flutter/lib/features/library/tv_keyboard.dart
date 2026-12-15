import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../kit.dart';
import 'search_model.dart';

class TvKeyboard extends StatefulWidget {
  const TvKeyboard(this.type, {super.key});
  final ValueChanged<String> type;
  @override
  State<TvKeyboard> createState() => _TvKeyboardState();
}

class _TvKeyboardState extends State<TvKeyboard> {
  bool digits = false;
  @override
  Widget build(BuildContext context) {
    final query = context.select<SearchModel, String>((m) => m.query);
    final keys = (digits ? '1234567890-.,&' : 'abcdefghijklmnopqrstuvwxyz')
        .split('');
    return Column(
      children: [
        gap(28),
        Row(
          children: [
            for (final label in ['ABC', '123'])
              Expanded(
                child: action(
                  label,
                  null,
                  () => setState(() => digits = label == '123'),
                  tv: true,
                  primary: digits == (label == '123'),
                  size: 60,
                ),
              ),
          ],
        ),
        gap(18),
        Expanded(
          child: GridView.count(
            crossAxisCount: 6,
            children: [
              for (final (i, k) in keys.indexed)
                Press(
                  k,
                  () => widget.type(query + k),
                  Center(child: text(k, 36)),
                  first: i == 0,
                ),
            ],
          ),
        ),
        Row(
          children: [
            for (final (label, value) in [
              ('Space', '$query '),
              (
                'Delete',
                query.isEmpty ? '' : query.characters.skipLast(1).toString(),
              ),
              ('Clear all', ''),
            ])
              Expanded(
                child: Press(
                  label,
                  () => widget.type(value),
                  SizedBox(height: 80, child: Center(child: text(label, 26))),
                ),
              ),
          ],
        ),
        gap(25),
      ],
    );
  }
}
