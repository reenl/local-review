export const noSourceComments = {
  meta: {
    type: 'problem',
    docs: {
      description: 'Report every source comment. ADR-0010 bans them.',
    },
    schema: [],
    messages: {
      banned: 'source comment: ADR-0010 bans them',
    },
  },
  create(context) {
    return {
      Program() {
        for (const comment of context.sourceCode.ast.comments) {
          context.report({ loc: comment.loc, messageId: 'banned' });
        }
      },
    };
  },
};
