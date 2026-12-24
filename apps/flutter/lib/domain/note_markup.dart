import 'package:markdown/markdown.dart' as md;

import 'answer_words.dart';
import 'plain_line.dart';

const _drawn = {
  'strong',
  'em',
  'del',
  'code',
  'ul',
  'ol',
  'blockquote',
  'table',
};
final _fence = RegExp(r'^[ \t]*(?:```|~~~)', multiLine: true);
final _heading = RegExp(r'^#{1,6}[ \t]+\S', multiLine: true);
final _link = RegExp(r'\]\(https?://');

bool carriesMarkup(String words) {
  if (_fence.hasMatch(words) ||
      _heading.hasMatch(words) ||
      _link.hasMatch(words)) {
    return true;
  }
  final nodes = md.Document(
    extensionSet: md.ExtensionSet.gitHubFlavored,
    encodeHtml: false,
  ).parse(listed(words));
  return nodes.any(_marked);
}

bool _marked(md.Node node) =>
    node is md.Element &&
    node.tag != 'pre' &&
    (_drawn.contains(node.tag) || (node.children ?? const []).any(_marked));

String previewed(String words) {
  if (!carriesMarkup(words)) return words;
  final plain = words.split('\n').map(plainLine).nonNulls.join('\n');
  return plain.isEmpty ? words : plain;
}
