package wordperch.server;

import com.openui.lang.Ast;
import com.openui.lang.AstNode;
import com.openui.lang.Builtins;
import com.openui.lang.ExpressionParser;
import com.openui.lang.Lexer;
import com.openui.lang.ParserPreprocess;
import com.openui.lang.RawStmt;
import com.openui.lang.Statements;
import com.openui.lang.TokenKind;
import kotlin.Unit;

/**
 * Whether a program uses a part of openui-lang outside WordPerch's static fragment, read with the library's own
 * lexer and parser: a code fence, a state statement, an operator, member or index access, a ternary, a builtin or
 * reserved call ({@code @X(…)}, {@code Action}, {@code Query}, {@code Mutation}), an object with an action's
 * {@code steps} or an AST's {@code k} key, or a string with half a surrogate pair. {@code wordperch-openui} refuses
 * exactly these. Java, because the library's parser is Kotlin-internal and only Java may call it.
 */
final class OpenUiFragment {
    private OpenUiFragment() {
    }

    static boolean dynamic(String program) {
        if (program.contains("```")) return true;
        String closed = Statements.INSTANCE.autoClose(ParserPreprocess.INSTANCE.preprocess(program)).text;
        for (RawStmt raw : Statements.INSTANCE.split(Lexer.INSTANCE.tokenize(closed))) {
            if (raw.idKind == TokenKind.StateVar) return true;
            boolean[] found = {false};
            Ast.INSTANCE.walk(ExpressionParser.Companion.parseExpression(raw.tokens).expr, node -> {
                found[0] |= dynamicNode(node);
                return Unit.INSTANCE;
            });
            if (found[0]) return true;
        }
        return false;
    }

    private static boolean dynamicNode(AstNode node) {
        if (node instanceof AstNode.BinOp || node instanceof AstNode.UnaryOp || node instanceof AstNode.Ternary
            || node instanceof AstNode.Member || node instanceof AstNode.Index || node instanceof AstNode.Assign
            || node instanceof AstNode.StateRef) return true;
        if (node instanceof AstNode.Comp comp) {
            return comp.isFunctionCall() || Builtins.INSTANCE.isBuiltin(comp.getName()) || Builtins.INSTANCE.isReservedCall(comp.getName());
        }
        if (node instanceof AstNode.Obj obj) {
            for (String key : obj.getKeys()) if (key.equals("steps") || key.equals("k") || halfSurrogate(key)) return true;
        }
        return node instanceof AstNode.Str str && halfSurrogate(str.getValue());
    }

    private static boolean halfSurrogate(String s) {
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (Character.isHighSurrogate(c) && i + 1 < s.length() && Character.isLowSurrogate(s.charAt(i + 1))) i++;
            else if (Character.isSurrogate(c)) return true;
        }
        return false;
    }
}
