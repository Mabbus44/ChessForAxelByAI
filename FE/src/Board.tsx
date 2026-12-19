export const PIECE_GLYPHS: Record<string, string> = {
  K: '♔', Q: '♕', R: '♖', B: '♗', N: '♘', P: '♙',
  k: '♚', q: '♛', r: '♜', b: '♝', n: '♞', p: '♟'
};

export function isWhitePiece(piece: string): boolean {
  return piece === piece.toUpperCase();
}

interface BoardProps {
  board: (string | null)[][];
  flipped: boolean;
  selected: { x: number; y: number } | null;
  lastMovedTo: { x: number; y: number } | null;
  targets: Set<string>;
  onSquareClick: (x: number, y: number) => void;
  active: boolean;
}

export function Board({ board, flipped, selected, lastMovedTo, targets, onSquareClick, active }: BoardProps) {
  const squares = [];
  for (let row = 0; row < 8; row++) {
    for (let col = 0; col < 8; col++) {
      const y = flipped ? row : 7 - row;
      const x = flipped ? 7 - col : col;
      const piece = board[y][x];
      const classes = ['square', (x + y) % 2 === 1 ? 'light' : 'dark'];
      if (selected?.x === x && selected?.y === y) classes.push('selected');
      if (lastMovedTo?.x === x && lastMovedTo?.y === y) classes.push('last-move');
      if (targets.has(`${x},${y}`)) classes.push('target');
      squares.push(
        <button key={`${x},${y}`} className={classes.join(' ')} onClick={() => onSquareClick(x, y)}>
          {piece && (
            <span className={isWhitePiece(piece) ? 'piece white-piece' : 'piece black-piece'}>
              {PIECE_GLYPHS[piece]}
            </span>
          )}
        </button>
      );
    }
  }
  return <div className={active ? 'board active' : 'board'}>{squares}</div>;
}
