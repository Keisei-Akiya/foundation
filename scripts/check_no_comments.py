import ast,io,re,subprocess,sys,tokenize

def rust(src):
    return [i for i,l in enumerate(src.split("\n"),1) if re.search(r"^\s*//|\s//\s|/\*",l)]

def python(src):
    lines=[t.start[0] for t in tokenize.generate_tokens(io.StringIO(src).readline) if t.type==tokenize.COMMENT and not t.string.startswith("#!")]
    for n in ast.walk(ast.parse(src)):
        if isinstance(n,(ast.Module,ast.FunctionDef,ast.AsyncFunctionDef,ast.ClassDef)) and n.body:
            b=n.body[0]
            if isinstance(b,ast.Expr) and isinstance(b.value,ast.Constant) and isinstance(b.value.value,str):
                lines.append(b.lineno)
    return lines

def shell(src):
    return [i for i,l in enumerate(src.split("\n"),1) if re.match(r"^\s*#",l) and not (i==1 and l.startswith("#!"))]

CHECKS={".rs":rust,".py":python,".sh":shell}
files=subprocess.run(["git","ls-files"],capture_output=True,text=True,check=True).stdout.split()
bad=[f"{f}:{n}" for f in files for ext,fn in CHECKS.items() if f.endswith(ext) for n in fn(open(f).read())]
if bad:
    print("\n".join(bad))
    print("コメントと docstring を書かない。意図は名前と型で表す。",file=sys.stderr)
    sys.exit(1)
