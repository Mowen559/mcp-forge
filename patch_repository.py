with open(r'd:\cloud\deepcloud\platform\ai-service-repository\server\src\repository.rs', 'r', encoding='utf-8') as f:
    lines = f.readlines()

new_lines = []
skip = False
for l in lines:
    if 'pub fn delete_tool' in l:
        skip = True
    if skip and '}' in l:
        skip = False
        continue
    if not skip and not 'delete from airepo_tools where id = ?1' in l:
        new_lines.append(l)

content = ''.join(new_lines)
content += """
pub fn delete_tool(connection: &Connection, tool_id: &str) -> Result<(), ApiError> {
    connection.execute(\"delete from airepo_tools where id = ?1\", [tool_id]).map(|_| ()).map_err(ApiError::internal)
}
"""
with open(r'd:\cloud\deepcloud\platform\ai-service-repository\server\src\repository.rs', 'w', encoding='utf-8') as f:
    f.write(content)
