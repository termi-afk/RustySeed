"""Parse errors."""


class ParseError(Exception):
    def __init__(self, message: str, path: str = "<string>", line: int = 0, column: int = 0):
        self.message = message
        self.path = path
        self.line = line
        self.column = column
        super().__init__(message)

    def __str__(self) -> str:
        return f"{self.path}:{self.line}:{self.column}: {self.message}"
