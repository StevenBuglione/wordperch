package wordperch.server

import java.util.Random

/** The synthetic programs behind `OpenUiVectorsTest`. Nothing here is model output or book text. */
internal object OpenUiCorpus {
    val blocks = listOf("Sources", "Trail", "Compare", "Summary", "Recall", "Practice")
    val fields = listOf("Thought", "Idea", "Reason", "Question", "Answer", "Tags")
    val studyKinds = setOf("Meaning", "Detail", "Context", "Definition", "Contrast", "Timeline", "Connections", "TurningPoint",
        "Evidence", "Highlights", "Question", "Recap", "Characters", "Reasoning", "Analogy", "Motivation",
        "Choice", "Recall", "Sequence", "Match", "TrueFalse", "Cloze", "Attribution", "Cause")
    private val components = studyKinds.filter { it != "Choice" && it != "Recall" && it != "Sequence" && it != "Match" &&
        it != "TrueFalse" && it != "Cloze" && it != "Attribution" && it != "Cause" }
    private val quizTypes = listOf("Choice", "Recall", "Sequence", "Match", "TrueFalse", "Cloze", "Attribution", "Cause", "Motivation")

    private const val FORMS = "root = Stack([note, reflection, card])\nnote = Entry(\"note\", [Thought(), Tags()])\n" +
        "reflection = Entry(\"reflection\", [Idea(), Reason(), Tags()])\ncard = Entry(\"card\", [Question(), Answer(), Tags()])"

    private fun composed(kinds: List<String>) = buildString {
        appendLine("root = Stack([${kinds.indices.joinToString(", ") { "part$it" }}])")
        kinds.forEachIndexed { i, name -> appendLine("part$i = Study$name(\"$i\")") }
    }

    private fun nested(levels: Int, open: String, close: String) = "root = Stack([" + open.repeat(levels) + "Summary()" + close.repeat(levels) + "])"

    private fun chain(levels: Int) = (listOf("root = Stack([a1])") + (1 until levels).map { "a$it = Stack([a${it + 1}])" } +
        "a$levels = Summary()").joinToString("\n")

    /** WordPerch's own programs: the answer layouts, Explain's, the study composer's and the forms. */
    private val shipped = listOf(
        "answer layout 1" to "root = Stack([Summary(), Sources()])",
        "answer layout 2" to "root = Stack([Trail(), Summary()])",
        "answer layout 3" to "root = Stack([Recall(), Summary(), Sources()])",
        "answer layout 4" to "root = Stack([Summary(), Compare()])",
        "answer layout 5" to "root = Stack([Summary(), Trail(), Practice()])",
        "answer layout 6" to "root = Stack([Summary(), Sources(), Practice()])",
        "explain with moments" to "root = Stack([Summary(), Trail()])",
        "forms" to FORMS,
        "compose one" to composed(listOf("Meaning")),
        "compose every component and quiz" to composed(components + quizTypes),
        "compose 46 parts" to composed((components + quizTypes + components + quizTypes).take(46)),
        "compose 47 parts" to composed((components + quizTypes + components + quizTypes).take(47)),
        "compose repeats" to composed(listOf("Question", "Question", "Recall", "Motivation", "Motivation")),
        "ask test compact" to "root=Stack([Compare(), Summary()])",
        "ask test recall twice" to "root = Stack([Summary(), Recall()])",
        "ask test two sources" to "root = Stack([Summary(), Sources(), Sources()])",
        "ask test link" to "root = Stack([Summary(), Link(\"http://test\")])",
        "ask test new field" to "root = Stack([Summary(), NewField()])",
    )

    private val accepted = listOf(
        "references" to "root = Stack([a, b])\na = Summary()\nb = Entry(\"x\", [c])\nc = StudyMeaning(\"0\")",
        "reference chain" to "root = Stack([x])\nx = y\ny = Summary()",
        "root by reference" to "root = main\nmain = Stack([Summary()])",
        "children by reference" to "list = [Summary(), Compare()]\nroot = Stack(list)",
        "shared reference" to "root = Stack([x, x, x])\nx = Entry(\"x\", [y, y])\ny = Tags()",
        "statement after use" to "root = Stack([later])\nlater = Trail()",
        "type token as name" to "root = Stack([Box])\nBox = Summary()",
        "empty stack" to "root = Stack([])",
        "stack without arguments" to "root = Stack()",
        "stack with null" to "root = Stack(null)",
        "null reference dropped" to "root = Stack([x, Summary()])\nx = null",
        "nested stack" to "root = Stack([Stack([Summary(), Stack([])])])",
        "entry without children" to "root = Stack([Entry(\"only a name\")])",
        "entry with null name" to "root = Stack([Entry(null, [Thought()])])",
        "study slot null" to "root = Stack([StudyMeaning(null)])",
        "study without slot" to "root = Stack([StudyMeaning()])",
        "values inside an entry" to "root = Stack([Entry(\"v\", [1, -2.5, 3e2, true, false, null, \"s\", [Tags()], {a: 1, \"b c\": [2]}])])",
        "numbers" to "root = Stack([Entry(\"n\", [0, 007, 1.25, 1e21, 1e-7, 123456789012345678, -0, 1e400, 1e])])",
        "object keys" to "root = Stack([Entry(\"o\", [{key: 1, Type: 2, \"str\": 3, 4: 5, 2.50: 6, 1e3: 7}])])",
        "object duplicate key" to "root = Stack([Entry(\"o\", [{a: 1, b: 2, a: 3}])])",
        "object proto key" to "root = Stack([Entry(\"o\", [{__proto__: 1, x: 2}])])",
        "object junk keys" to "root = Stack([Entry(\"o\", [{[: 1, , : 2}])])",
        "double-quoted escapes" to "root = Stack([Entry(\"q\\\"\\\\\\/\\b\\f\\n\\r\\t\\u0041\\u00e9\", [])])",
        "surrogate pair escape" to "root = Stack([Entry(\"\\ud83d\\udcda\", [])])",
        "invalid escape kept raw" to "root = Stack([Entry(\"a\\qb\", [])])",
        "short unicode escape kept raw" to "root = Stack([Entry(\"\\u12\", [])])",
        "control character kept raw" to "root = Stack([Entry(\"tab\there\", [])])",
        "single-quoted" to "root = Stack([Entry('it\\'s \\n \\t \\\\ \\x \"q\"', [StudyMeaning('1')])])",
        "unicode text" to "root = Stack([Entry(\"Les Misérables · 吾輩は猫である · ספר · 📚🧭\", [])])",
        "unicode outside strings" to "root = Stack([Summary(), é Compare()])",
        "comment lines" to "# a note\n// another\nroot = Stack([Summary()]) # after\n// end",
        "comment markers in strings" to "root = Stack([Entry(\"# not // a comment\", [])])",
        "comment in single quotes" to "root = Stack([Entry('# kept', [])])",
        "multi-line array" to "root = Stack([\n  Summary(),\n  Compare()\n])",
        "crlf" to "root = Stack([Summary()])\r\nx = Compare()\r\nroot2 = x",
        "tabs and spaces" to "\t root\t=\tStack( [ Summary( ) ,Compare() ] )\t",
        "unicode spaces around" to "\u00a0\u2003\ufeffroot = Stack([Summary()])\u3000\u2028",
        "vertical tab and form feed" to "root\u000b=\u000cStack([Summary()])",
        "trailing comma" to "root = Stack([Summary(),])",
        "missing commas" to "root = Stack([Summary() Compare() Trail()])",
        "extra commas" to "root = Stack([, Summary(), , Compare()])",
        "trailing tokens ignored" to "root = Stack([Summary()]) Compare() ]",
        "junk lines skipped" to "hello world\n= nothing\n123\nroot = Stack([Summary()])",
        "semicolon" to "root = Stack([Summary()]);",
        "empty statement" to "x =\nroot = Stack([Summary()])",
        "later root wins" to "root = Stack([Compare()])\nroot = Stack([Summary()])",
        "grouping parentheses" to "root = Stack([(Summary()), ((Compare()))])",
        "lowercase call is a reference" to "root = Stack([s()])\ns = Summary()",
        "builtin name is a reference" to "root = Stack([Count])\nCount = Summary()",
        "unbalanced closers ignored" to "root = Stack([Summary()]))]}",
        "mismatched closer" to "root = Stack([Summary())])",
        "stack 62 deep" to nested(62, "Stack([", "])"),
        "arrays 125 deep" to nested(125, "[", "]"),
        "reference chain 42" to chain(42),
        "reference reused deeper" to "root = Stack([a, Stack([Stack([a])])])\na = Entry(\"x\", [b])\nb = Entry(\"y\", [Tags()])",
        "reference reused just inside the limit" to "root = Stack([a, " + "[".repeat(55) + "a" + "]".repeat(55) + "])\na = Entry(\"x\", " + "[".repeat(60) + "]".repeat(60) + ")",
    )

    private val rejected = listOf(
        "empty" to "",
        "spaces only" to " \t\n ",
        "comments only" to "# nothing\n// here",
        "no statement" to "Stack([Summary()])",
        "unclosed paren" to "root = Stack([Summary()]",
        "unclosed bracket" to "root = Stack([Summary()",
        "unclosed brace" to "root = Stack([Entry(\"x\", [{a: 1])])",
        "unclosed string" to "root = Stack([Entry(\"x, [])])",
        "unclosed single quote" to "root = Stack([Entry('x, [])])",
        "escape at end" to "root = Stack([Entry(\"x\\",
        "no root statement" to "main = Stack([Summary()])",
        "no root and no stack" to "main = Summary()",
        "root is an array" to "root = [Stack([])]",
        "root is a string" to "root = \"Stack\"",
        "root is a number" to "root = 3",
        "root is null" to "root = null",
        "root is a reference to a value" to "root = x\nx = [Summary()]",
        "root is not a stack" to "root = Summary()",
        "root is an entry" to "root = Entry(\"x\", [Thought()])",
        "unknown root component" to "root = Page([Summary()])",
        "unresolved" to "root = Stack([missing])",
        "unresolved deeper" to "root = Stack([x])\nx = y",
        "builtin name unresolved" to "root = Stack([Count()])",
        "self reference" to "root = Stack([root])",
        "cycle" to "root = Stack([a])\na = Entry(\"x\", [b])\nb = Entry(\"y\", [a])",
        "orphaned" to "root = Stack([Summary()])\nunused = Compare()",
        "orphaned value" to "x = 1\nroot = Stack([])",
        "unknown component" to "root = Stack([Summary(), Banner()])",
        "unknown nested in entry" to "root = Stack([Entry(\"x\", [Banner()])])",
        "unknown inside object" to "root = Stack([Entry(\"x\", [{a: Banner()}])])",
        "unknown behind reference" to "root = Stack([x])\nx = Banner()",
        "excess arguments" to "root = Stack([Summary(1)])",
        "excess on stack" to "root = Stack([Summary()], [])",
        "excess on study" to "root = Stack([StudyMeaning(\"0\", \"1\")])",
        "slot number" to "root = Stack([StudyMeaning(0)])",
        "slot boolean" to "root = Stack([StudyMeaning(true)])",
        "slot array" to "root = Stack([StudyMeaning([\"0\"])])",
        "slot object" to "root = Stack([StudyMeaning({a: \"0\"})])",
        "slot component" to "root = Stack([StudyMeaning(Summary())])",
        "slot number by reference" to "root = Stack([StudyMeaning(s)])\ns = 0",
        "name number" to "root = Stack([Entry(1, [])])",
        "children string" to "root = Stack(\"Summary\")",
        "children object" to "root = Stack({children: [Summary()]})",
        "children component" to "root = Stack(Summary())",
        "children number" to "root = Stack(2)",
        "entry children string" to "root = Stack([Entry(\"x\", \"y\")])",
        "child null" to "root = Stack([Summary(), null])",
        "child string" to "root = Stack([Summary(), \"text\"])",
        "child number" to "root = Stack([1])",
        "child boolean" to "root = Stack([true])",
        "child array" to "root = Stack([[Summary()]])",
        "child object" to "root = Stack([{a: Summary()}])",
        "child junk" to "root = Stack([Summary(), :])",
        "stack 63 deep" to nested(63, "Stack([", "])"),
        "arrays 126 deep" to nested(126, "[", "]"),
        "arrays 200 deep" to nested(200, "[", "]"),
        "reference chain 43" to chain(43),
        "deep orphan" to "root = Stack([])\n" + nested(130, "[", "]").replace("root = ", "deep = "),
        "reused reference with an unresolved name" to "root = Stack([a, a, Entry(\"z\", [a])])\na = Entry(\"x\", [missing])",
        "reused reference with an error" to "root = Stack([a, Entry(\"z\", [a]), a])\na = Summary(1)",
        "reused reference with a nested error" to "root = Stack([a, a])\na = Entry(\"x\", [b, b, Foo()])\nb = Entry(\"y\", [Tags(2)])",
        "reused reference too deep the second time" to "root = Stack([a, " + "[".repeat(60) + "a" + "]".repeat(60) + "])\na = Entry(\"x\", " + "[".repeat(60) + "]".repeat(60) + ")",
        "reused deep reference past the limit" to "root = Stack([a, " + "[".repeat(10) + "a" + "]".repeat(10) + "])\na = Entry(\"x\", " + "[".repeat(130) + "]".repeat(130) + ")",
        "depth limit in two statements" to "root = Stack([a, b])\na = " + "[".repeat(130) + "]".repeat(130) + "\nb = " + "[".repeat(130) + "]".repeat(130),
        "cycle reused" to "root = Stack([a, b, a])\na = Entry(\"x\", [b])\nb = Entry(\"y\", [a])",
        "cycle with an error" to "root = Stack([a, a])\na = Entry(\"x\", [b, Summary(1)])\nb = Entry(\"y\", [a, Recall(2)])",
    )

    val programs: List<Pair<String, String>> = shipped + accepted + rejected

    /** Programs using the parts of the language WordPerch never writes. Rust refuses them all; the JVM may not. */
    val dynamic = listOf(
        "ask test mutation inline" to "root = Stack([Summary(), Mutation()])",
        "ask test mutation statement" to "root = Stack([Summary(), Sources()])\nextra = Mutation()",
        "named arguments" to "root = Stack(children: [Summary()])",
        "query statement" to "q = Query(\"tool\", {})\nroot = Stack([Summary()])",
        "ternary" to "root = Stack([true ? Summary() : Compare()])",
        "ternary across lines" to "root = Stack([x])\nx = false\n  ? Summary()\n  : Compare()",
        "addition" to "root = Stack([Summary(), 1 + 2])",
        "comparison" to "root = Stack([Entry(\"x\", [1 == 1, 2 < 3])])",
        "negation" to "root = Stack([Entry(\"x\", [!true, -x])])\nx = 1",
        "member" to "root = Stack([o.a])\no = {a: Summary()}",
        "index" to "root = Stack([[Summary()][0]])",
        "index after a call" to "root = Stack([Summary() [Compare()]])",
        "index in an entry" to "root = Stack([Entry(\"x\", [Summary()[0]])])",
        "state" to "\$open = true\nroot = Stack([Summary()])",
        "state reference" to "\$title = \"x\"\nroot = Stack([Entry(\$title, [])])",
        "builtin call" to "root = Stack([Entry(\"x\", [@Count([1, 2])])])",
        "unknown builtin" to "root = Stack([@Nope()])",
        "action" to "root = Stack([Entry(\"x\", [Action([])])])",
        "steps object" to "root = Stack([Entry(\"x\", [{steps: []}])])",
        "code fence" to "```openui\nroot = Stack([Summary()])\n```",
        "code fence with prose" to "Here it is:\n```\nroot = Stack([Compare()])\n```\nDone.",
        "lone surrogate escape" to "root = Stack([Entry(\"\\ud83d\", [])])",
    )

    class Large(val name: String, val prefix: String, val part: String, val separator: String, val count: Int, val suffix: String) {
        fun program() = prefix + List(count) { part }.joinToString(separator) + suffix
    }

    val large = listOf(
        Large("twenty thousand children", "root = Stack([", "Summary()", ", ", 20_000, "])"),
        Large("twenty thousand statements", "root = Stack([a])\n", "a = Summary()", "\n", 20_000, ""),
        Large("a long slot", "root = Stack([StudyMeaning(\"", "x", "", 200_000, "\")])"),
        Large("a long name with escapes", "root = Stack([Entry(\"", "\\u00e9\\n", "", 50_000, "\", [Tags()])])"),
        Large("long comment", "root = Stack([Summary()]) # ", "z", "", 100_000, ""),
        Large("many blank lines", "", "\n", "", 50_000, "root = Stack([Compare()])"),
        Large("many unresolved", "root = Stack([", "u", ", ", 5_000, "])"),
        Large("deep parentheses", "root = Stack([", "(", "", 5_000, "Summary()])"),
        Large("deep brackets closed", "root = Stack([", "[", "", 3_000, "Summary()" + "]".repeat(3_000) + "])"),
    )

    // ---- fuzz ----

    private val vocabulary = listOf("root", "x", "y", "note", "=", "(", ")", "[", "]", "{", "}", ",", ":", "\n", "Stack", "Entry",
        "Summary", "Compare", "Sources", "Recall", "Practice", "Thought", "Tags", "StudyMeaning", "StudyChoice", "Banner",
        "\"0\"", "\"note\"", "'q'", "1", "2.5", "null", "true", "#", "//", "\"", "'", "Count")
    private fun tokens(program: String): List<String> =
        Regex("""\n|"(?:[^"\\\n]|\\.)*"|'(?:[^'\\\n]|\\.)*'|[A-Za-z_$][A-Za-z0-9_]*|-?[0-9][0-9.eE+-]*|//|\S""").findAll(program).map { it.value }.toList()

    /** Token-level mutations of the seeds: delete, repeat, swap, insert or replace one to three tokens, with a fixed seed. */
    fun fuzz(seeds: List<String>): List<String> {
        val random = Random(268L)
        val sources = seeds.filter { it.length in 1..400 }.map { tokens(it) }
        val out = LinkedHashSet<String>()
        while (out.size < 1_500) {
            var t = sources[random.nextInt(sources.size)].toMutableList()
            repeat(1 + random.nextInt(3)) { t = mutate(t, random) }
            out += t.joinToString(" ").replace(" \n ", "\n")
        }
        return out.toList()
    }

    private fun mutate(t: MutableList<String>, random: Random): MutableList<String> {
        if (t.isEmpty()) return mutableListOf(vocabulary[random.nextInt(vocabulary.size)])
        val i = random.nextInt(t.size)
        when (random.nextInt(5)) {
            0 -> t.removeAt(i)
            1 -> t.add(i, t[i])
            2 -> if (i + 1 < t.size) { val a = t[i]; t[i] = t[i + 1]; t[i + 1] = a }
            3 -> t.add(i, vocabulary[random.nextInt(vocabulary.size)])
            else -> t[i] = vocabulary[random.nextInt(vocabulary.size)]
        }
        return t
    }

    // ---- answer and compose ----

    fun answers(): List<String?> {
        val names = blocks + listOf("Banner", "Mutation", "Thought", "summary")
        val out = mutableListOf<String?>(null, "", "root = Stack([])", "root = Stack([Summary()])")
        for (a in blocks) for (b in blocks) {
            out += "root = Stack([$a(), $b()])"
            for (c in blocks) {
                out += "root = Stack([$a(), $b(), $c()])"
                for (d in blocks) if (setOf(a, b, c, d).size >= 3) out += "root = Stack([$a(), $b(), $c(), $d()])"
            }
        }
        for (n in names.drop(blocks.size)) out += listOf("root = Stack([Summary(), $n()])", "root = Stack([$n(), Summary(), Sources()])")
        out += listOf("root = Stack([Summary(), Sources(), Practice(), Trail(), Compare()])", "root=Stack([Summary(),Sources()])",
            "root \t=\n Stack([\u000b Summary() ,\u000c Sources() \r])", " root = Stack([Summary(), Sources()])",
            "root = Stack([Summary(), Sources()]) ", "root = Stack([Summary(), Sources()])\n", "Root = Stack([Summary(), Sources()])",
            "root = Stack([Summary( ), Sources()])", "root = Stack([Summary(), Sources()])\nextra = Mutation()",
            "root = stack([Summary(), Sources()])", "root = Stack([Summary(),Sources(),Practice()" + " ".repeat(100) + "])",
            "root = Stack([Summary(),Sources(),Practice()" + " ".repeat(140) + "])", "root = Stack([Summary(), Sources()])\u00a0",
            "root = Stack([Summary(), Sources(), Recall()])", "root = Stack([Practice(), Summary(), Sources()])")
        return out.distinct()
    }

    fun compositions(): List<Pair<List<String>, List<String>>> = listOf(
        emptyList<String>() to emptyList(),
        listOf("Meaning") to emptyList(),
        emptyList<String>() to listOf("Choice"),
        components to quizTypes,
        listOf("Question", "Recap", "Question") to listOf("Recall", "Motivation", "Recall"),
        (components + components + components).take(37) to quizTypes,
        (components + components + components).take(38) to quizTypes,
        components to (quizTypes + quizTypes + quizTypes + quizTypes).take(30),
        components to (quizTypes + quizTypes + quizTypes + quizTypes).take(31),
        listOf("OpenUrl") to emptyList(),
        listOf("Choice") to emptyList(),
        emptyList<String>() to listOf("Meaning"),
        listOf("Motivation") to listOf("Motivation"),
        listOf("meaning") to emptyList(),
        listOf("") to emptyList(),
    )
}
